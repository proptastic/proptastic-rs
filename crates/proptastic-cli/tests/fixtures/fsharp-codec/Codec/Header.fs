// The fuzzing page's header reader in F#, as the docs' F# twin has it: a bug only one shape of
// input reaches, and two other ways to write its check of the magic bytes, each compared as the
// C# fixture's are, so a guided search sees the same branches.
module Codec.Header

/// A file's header: how many blocks it holds, and each one's size.
type Header = { Blocks: byte; BlockSize: byte }

let magic = [| 0xCAuy; 0xFEuy; 0xBAuy; 0xBEuy |]

/// Whether the bytes start with the magic, compared byte by byte.
let rec startsWithMagic (bytes: byte array) at =
    at = magic.Length || bytes[at] = magic[at] && startsWithMagic bytes (at + 1)

/// The header the bytes start with, if they start with one.
let read (bytes: byte array) =
    if bytes.Length < 6 || not (startsWithMagic bytes 0) then
        None
    else
        let blocks = bytes[4]
        let size = bytes[5]

        Some
            {
                Blocks = blocks
                BlockSize = size / blocks
            }

/// The magic compared byte by byte as sbytes, signed, where 0xCA is -54.
let blockSizeSigned (bytes: byte array) =
    let signed at = sbyte bytes[at]

    if bytes.Length < 6 then
        None
    elif
        signed 0 <> -54y
        || signed 1 <> -2y
        || signed 2 <> -70y
        || signed 3 <> -66y
    then
        None
    else
        Some(bytes[5] / bytes[4])

/// The magic read as one uint32, and compared at once.
let blockSizeWhole (bytes: byte array) =
    if bytes.Length < 6 then
        None
    else
        let magic =
            uint32 bytes[0] <<< 24
            ||| (uint32 bytes[1] <<< 16)
            ||| (uint32 bytes[2] <<< 8)
            ||| uint32 bytes[3]

        if magic <> 0xCAFE_BABEu then
            None
        else
            Some(bytes[5] / bytes[4])
