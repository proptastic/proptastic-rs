- **The Rust library draws byte strings, and their base64 and hex.** `bytes()` draws `Vec<u8>`s,
  sized by `.of_size(…)` and `.non_empty()`, each byte from 0x00 to 0xFF, and one try in 8 an
  edge, empty, all zero or all 0xFF. `.in_base64()` draws them as base64 text, the standard
  alphabet padded unless `.url_safe()` or `.unpadded()` says, and `.in_hex()` as hex, lower case
  or upper; the text is encoded from the drawn bytes, so a shrink stays canonical, and
  `.non_canonical()` draws text a strict decoder must refuse, non-zero pad bits or wrong padding
  in base64, a digit too many in hex. Each draws the choices the Java edition draws. A `Vec<u8>`
  shows in hex, as a byte string, `b"\x00\xff".to_vec()`, on the counterexample line and the pin
  line alike.
