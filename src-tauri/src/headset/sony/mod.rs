//! Sony WH-1000XM6 control.

mod device;
#[cfg(test)]
mod fake;
mod link;
mod protocol;
mod socket;

pub use device::SonyConnector;
