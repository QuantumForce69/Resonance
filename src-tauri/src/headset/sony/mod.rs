//! Sony WH-1000XM6 control.

pub mod device;
#[cfg(test)]
pub(crate) mod fake;
pub mod link;
pub mod protocol;
pub mod socket;

pub use device::SonyConnector;
