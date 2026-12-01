# term-seal

Tapa's own, not copied from Dango. Files encrypted on disk (E17), the restored state and the editor's recovery copies: AES-256 in counter mode and HMAC-SHA-256 over the whole file, both from CommonCrypto, with a random key kept in the keychain under the bundle identifier as its service (E19), asked for once per session.
