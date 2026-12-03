// The session simulated dock (`screendock_testkit::fake_dock`) drives the host side through
// either a Unix datagram socket pair (`FakeDock` on cfg(unix)) or, with the transport-hidapi
// feature, an in-memory duplex over HidapiHandle (cfg(windows)); a handful of tests in
// `handshake` that exercise the Unix-only hidraw adapter directly, rather than through
// FakeDock, stay cfg(unix) individually instead of gating this whole binary.

mod dock;
mod handshake;
