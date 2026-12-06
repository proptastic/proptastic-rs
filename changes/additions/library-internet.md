- **A Rust property draws IP addresses, host names, emails and URLs: `proptastic::internet`.**
  `ip_addresses()` draws `std::net::IpAddr`, version 4 first, with edges at loopback, the private
  ranges and the version 6 forms; `domains()` RFC 1123 host names; `emails()` addresses both RFC
  5322's dot-atom and HTML accept; and `urls()` `http` and `https` URLs a WHATWG parser leaves as
  they are. Each is built, never filtered, so a failure shrinks to `0.0.0.0`, `a.com`, `a@a.com`
  or `https://a.com/`. `domains_under(…)`, `emails_at(…)` and `urls_at(…)` take the test's own
  top-level domains or hosts. The words are provisional: a profile may change in a minor release.
