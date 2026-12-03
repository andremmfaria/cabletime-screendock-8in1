// The session simulated dock (`screendock_testkit::fake_dock`) and the hidraw loopback handle
// it drives are both Unix only; this whole integration test binary compiles to zero tests on
// any other platform rather than failing to build.
#![cfg(unix)]

mod dock;
mod handshake;
