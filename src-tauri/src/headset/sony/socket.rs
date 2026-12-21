//! Finds the connected headphones and opens their control channel over classic Bluetooth (Winsock RFCOMM).

use std::{io, mem::size_of, sync::Arc, time::Duration};

use tokio::sync::mpsc;
use windows::{
    core::{GUID, PSTR},
    Win32::{
        Devices::Bluetooth::*,
        Foundation::{CloseHandle, HANDLE},
        Networking::WinSock::{
            closesocket, connect, getsockopt, ioctlsocket, recv, select, send, setsockopt, shutdown, socket, WSAGetLastError,
            WSAStartup, FD_SET, FIONBIO, SD_BOTH, SEND_RECV_FLAGS, SOCKADDR, SOCKET, SOCKET_ERROR, SOCK_STREAM, SOL_SOCKET, SO_ERROR,
            SO_SNDTIMEO, TIMEVAL, WSADATA, WSAEWOULDBLOCK,
        },
    },
};

use super::link::Pipe;

/// Sony's control service on the XM5 and newer.
const SERVICE: GUID = GUID::from_u128(0x956C7B26_D49A_4BA8_B03F_B17D393CB6E2);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const SEND_TIMEOUT_MS: u32 = 5000;

/// Name and address of a connected headset whose Bluetooth name contains `name`. Doesn't scan the air.
pub fn find_connected(name: &str) -> Option<(String, u64)> {
    let mut radio = HANDLE::default();
    let params = BLUETOOTH_FIND_RADIO_PARAMS { dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32 };
    // SAFETY: the structs carry their sizes, outlive the calls, and every handle opened is closed.
    unsafe {
        let radios = BluetoothFindFirstRadio(&params, &mut radio).ok()?; // an error means no Bluetooth
        let mut found = None;
        loop {
            found = found.or_else(|| find_on_radio(radio, name));
            let _ = CloseHandle(radio);
            if BluetoothFindNextRadio(radios, &mut radio).is_err() {
                break;
            }
        }
        let _ = BluetoothFindRadioClose(radios);
        found
    }
}

/// # Safety
/// `radio` must be an open radio handle.
unsafe fn find_on_radio(radio: HANDLE, name: &str) -> Option<(String, u64)> {
    let search = BLUETOOTH_DEVICE_SEARCH_PARAMS {
        dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
        fReturnAuthenticated: true.into(),
        fReturnRemembered: true.into(),
        fReturnConnected: true.into(),
        hRadio: radio,
        ..Default::default()
    };
    let mut info = BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
    let devices = BluetoothFindFirstDevice(&search, &mut info).ok()?;
    let mut found = None;
    loop {
        let len = info.szName.iter().position(|c| *c == 0).unwrap_or(info.szName.len());
        let device = String::from_utf16_lossy(&info.szName[..len]);
        if info.fConnected.as_bool() && device.contains(name) {
            found = Some((device, info.Address.Anonymous.ullLong));
            break;
        }
        if BluetoothFindNextDevice(devices, &mut info).is_err() {
            break;
        }
    }
    let _ = BluetoothFindDeviceClose(devices);
    found
}

struct Socket(SOCKET);

impl Drop for Socket {
    fn drop(&mut self) {
        // SAFETY: the socket is ours and closed once.
        unsafe { closesocket(self.0) };
    }
}

fn last_error() -> io::Error {
    // SAFETY: no preconditions.
    io::Error::from_raw_os_error(unsafe { WSAGetLastError() }.0)
}

fn check(result: i32) -> io::Result<()> {
    if result == SOCKET_ERROR {
        Err(last_error())
    } else {
        Ok(())
    }
}

fn open_socket(address: u64) -> io::Result<Socket> {
    let target = SOCKADDR_BTH { addressFamily: AF_BTH, btAddr: address, serviceClassId: SERVICE, port: 0 };
    // SAFETY: plain Winsock calls; every pointer refers to a local that outlives its call.
    unsafe {
        let startup = WSAStartup(0x0202, &mut WSADATA::default()); // reference counted; never cleaned up
        if startup != 0 {
            return Err(io::Error::from_raw_os_error(startup));
        }
        let s = Socket(socket(i32::from(AF_BTH), SOCK_STREAM, BTHPROTO_RFCOMM as i32).map_err(io::Error::other)?);
        check(ioctlsocket(s.0, FIONBIO, &mut 1))?;
        let target = std::ptr::from_ref(&target).cast::<SOCKADDR>();
        if connect(s.0, target, size_of::<SOCKADDR_BTH>() as i32) == SOCKET_ERROR {
            if WSAGetLastError() != WSAEWOULDBLOCK {
                return Err(last_error());
            }
            let mut writable = FD_SET { fd_count: 1, ..Default::default() };
            writable.fd_array[0] = s.0;
            let mut failed = writable;
            let limit = TIMEVAL { tv_sec: CONNECT_TIMEOUT.as_secs() as i32, tv_usec: 0 };
            let ready = select(0, None, Some(&mut writable), Some(&mut failed), Some(&limit));
            check(ready)?;
            if ready == 0 {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let mut code = 0i32;
            let mut len = size_of::<i32>() as i32;
            check(getsockopt(s.0, SOL_SOCKET, SO_ERROR, PSTR(std::ptr::from_mut(&mut code).cast()), &mut len))?;
            if code != 0 {
                return Err(io::Error::from_raw_os_error(code));
            }
        }
        check(ioctlsocket(s.0, FIONBIO, &mut 0))?;
        check(setsockopt(s.0, SOL_SOCKET, SO_SNDTIMEO, Some(&SEND_TIMEOUT_MS.to_ne_bytes())))?;
        Ok(s)
    }
}

/// Connects and moves bytes on two threads that sleep until there's something to do. Dropping the pipe ends both.
/// Blocks for up to `CONNECT_TIMEOUT`.
pub fn open(address: u64) -> io::Result<Pipe> {
    let socket = Arc::new(open_socket(address)?);
    let (tx, mut to_send) = mpsc::unbounded_channel::<Vec<u8>>();
    let (received, rx) = mpsc::unbounded_channel();

    let reader = socket.clone();
    std::thread::Builder::new().name("headset-read".into()).spawn(move || {
        let mut buf = [0u8; 2048];
        loop {
            // SAFETY: the socket stays open while this thread holds it.
            let n = unsafe { recv(reader.0, &mut buf, SEND_RECV_FLAGS(0)) };
            if n <= 0 || received.send(buf[..n as usize].to_vec()).is_err() {
                break;
            }
        }
    })?;
    std::thread::Builder::new().name("headset-write".into()).spawn(move || {
        while let Some(frame) = to_send.blocking_recv() {
            // SAFETY: as above. Frames are tiny, so a short write means the link is failing.
            if unsafe { send(socket.0, &frame, SEND_RECV_FLAGS(0)) } != frame.len() as i32 {
                break;
            }
        }
        // SAFETY: as above. This also wakes the reader.
        unsafe { shutdown(socket.0, SD_BOTH) };
    })?;
    Ok(Pipe { tx, rx })
}
