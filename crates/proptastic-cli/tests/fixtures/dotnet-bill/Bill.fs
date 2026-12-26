// The bill before it's fixed: each pays the same share, so the leftover cents go unpaid.
module Billing.Bill

/// Each person's share.
let split (totalInCents: int64) (people: int) : int64 list =
    List.replicate people (totalInCents / int64 people)
