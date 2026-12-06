//! The decoding service, which launchd starts in an App Sandbox of its own, without the user's files and the network.

fn main() {
    splat_decoder::service_main();
}
