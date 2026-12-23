//! The app's executable.

#[global_allocator]
static ALLOCATOR: ide_core::memory::Allocator = ide_core::memory::Allocator;

fn main() {
    tapa::run();
}
