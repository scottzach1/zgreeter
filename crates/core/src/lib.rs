//! Everything about zgreeter that needs no Wayland, sockets, files, processes or clock.
#![forbid(unsafe_code)]

pub mod config;
pub mod layout;
pub mod login;
pub mod message;
pub mod secret;
pub mod view;
