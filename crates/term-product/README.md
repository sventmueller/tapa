# term-product

Tapa's own. The product's name and the identifiers its stored data hangs on, in one place for the app and the build tool (E19). Only the app and `xtask` depend on it; every other crate gets the identity handed over at start through `term_base::set_identity` (E3), and `cargo xtask structure` fails on the product's name anywhere else in the code. The display name may change at any time; the bundle identifier, the keychain service and the data folders may not, since changing one strands users' data.
