// The bill's property, which fails as the split drops the leftover cents: an F# test named with
// spaces, as F# names one in double backticks.
module Billing.BillTests

open Billing.Bill
open Proptastic.FSharp
open Xunit

let bills = integersOf<int64>() |> Domain.atLeast 0L |> Domain.atMost 100_000L
let people = integers () |> Domain.atLeast 1 |> Domain.atMost 12

[<Fact>]
let ``splitting a bill keeps every cent`` () =
    forAll (bills, people)
    |> check (fun totalInCents people ->
        let paid = split totalInCents people |> List.sum
        Assert.Equal(totalInCents, paid))
