// The session simulated dock (`screendock_testkit::fake_dock`) drives the host side through
// either a Unix datagram socket pair (`FakeDock` on cfg(unix)) or, with the transport-hidapi
// feature, an in-memory duplex over HidapiHandle (cfg(windows)); on Windows without that
// feature (e.g. the windows-encode-mf CI job's `--features encode-mf` build), testkit exports
// no fake_dock module at all, so this whole binary must not compile there either. A handful of
// tests in `handshake` that exercise the Unix-only hidraw adapter directly, rather than through
// FakeDock, stay cfg(unix) individually instead of needing their own, narrower gate here.
#![cfg(any(unix, all(windows, feature = "transport-hidapi")))]

mod dock;
mod handshake;
