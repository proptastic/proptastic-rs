//! Test first: paging a list, each version of `pages` as the worked example and the refactor
//! write it, one module each.

pub mod stub {
    // snippet: test-first-stub
    /// How many pages a list of items needs, a number of items to a page.
    pub fn pages(items: i32, per_page: i32) -> i32 {
        let _ = (items, per_page);
        0
    }
    // end snippet
}

pub mod constant {
    /// How many pages a list of items needs, a number of items to a page.
    pub fn pages(items: i32, per_page: i32) -> i32 {
        let _ = (items, per_page);
        1
    }
}

pub mod one_each {
    // snippet: test-first-one-each
    /// How many pages a list of items needs, a number of items to a page.
    pub fn pages(items: i32, per_page: i32) -> i32 {
        let _ = per_page;
        items
    }
    // end snippet
}

pub mod round_down {
    // snippet: test-first-round-down
    /// How many pages a list of items needs, a number of items to a page.
    pub fn pages(items: i32, per_page: i32) -> i32 {
        items / per_page
    }
    // end snippet
}

pub mod round_up {
    // snippet: test-first-round-up
    /// How many pages a list of items needs, a number of items to a page.
    pub fn pages(items: i32, per_page: i32) -> i32 {
        (items + per_page - 1) / per_page
    }
    // end snippet
}

pub mod green {
    // snippet: test-first-green
    /// How many pages a list of items needs, a number of items to a page.
    pub fn pages(items: i32, per_page: i32) -> i32 {
        items / per_page + i32::from(items % per_page != 0)
    }
    // end snippet
}

pub mod refactor {
    // snippet: test-first-refactor
    /// How many pages a list of items needs, a number of items to a page.
    pub fn pages(items: i32, per_page: i32) -> i32 {
        (items - 1) / per_page + 1
    }
    // end snippet
}

pub mod refactored {
    // snippet: test-first-refactored
    /// How many pages a list of items needs, a number of items to a page.
    pub fn pages(items: i32, per_page: i32) -> i32 {
        if items == 0 {
            0
        } else {
            (items - 1) / per_page + 1
        }
    }
    // end snippet
}

pub mod before {
    // snippet: test-first-pages-before
    /// The pages a list needs, as the code said it before the refactor.
    pub fn pages_before(items: i32, per_page: i32) -> i32 {
        items / per_page + i32::from(items % per_page != 0)
    }
    // end snippet
}
