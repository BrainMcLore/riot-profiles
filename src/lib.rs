pub mod core;
mod desktop;
#[path = "app_launch.rs"]
pub mod mobile;
#[path = "owner_install.rs"]
pub mod phone;
pub mod preload;
mod runtime;
pub mod sdk;

#[cfg(test)]
mod live_tests;
