/// The fuzzing page's properties in F#: any bytes read as a header or as none, the magic checked
/// in a loop, as signed bytes, and as one uint32.
module Codec.Tests.HeaderTests

open Codec.Header
open Proptastic.FSharp
open Xunit

let anyBytes = bytes () |> Domain.ofSize (AtLeast 6, AtMost 12)

[<Fact>]
let ``any bytes read as a header or none`` () =
    forAll anyBytes |> check (fun bytes -> read bytes |> ignore)

[<Fact>]
let ``any bytes size a block signed or none`` () =
    forAll anyBytes |> check (fun bytes -> blockSizeSigned bytes |> ignore)

[<Fact>]
let ``any bytes size a block whole or none`` () =
    forAll anyBytes |> check (fun bytes -> blockSizeWhole bytes |> ignore)
