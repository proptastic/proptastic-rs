//! The `internet` module (decision 94): IP addresses, host names, emails and URLs. Each is drawn
//! by construction in the profile its word names, so every value, and every value a failure
//! shrinks to, is in it. The words are provisional: a profile may change in a minor release
//! (decision 83). The module builds on the library's public words alone.
//!
//! ```
//! use proptastic::for_all;
//! use proptastic::internet::emails;
//!
//! // A doctest runs where no test's name can be seen, so the property names itself.
//! for_all(emails())
//!     .id("an_email_has_one_at")
//!     .tries(50)
//!     .check(|email| assert_eq!(email.matches('@').count(), 1));
//! ```
//!
//! Rust has no overloads, so the forms that take the test's own top-level domains or hosts have
//! names of their own, as `domain_of` has (R4): `domains_under`, `emails_at` and `urls_at`.

use std::fmt::Write;
use std::marker::PhantomData;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::domains::{Edges, Elements, Integers, Lists, Matching, Named, OneOf, Optionals};
use crate::{
    Domain, IntoDomain, Source, at_most, domain, elements, integers, lists, one_of, optionals,
    strings,
};

/// The top-level domains [`domains`] draws under: common ones, and the reserved one.
pub(crate) const TOP_LEVEL: [&str; 6] = ["com", "org", "net", "io", "dev", "example"];

/// A host name's label: letters, digits and hyphens, 1 to 63, no hyphen at either end.
pub(crate) const LABEL: &str = "[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?";

/// The most characters a host name has, without its trailing dot.
pub(crate) const MOST_HOST: usize = 253;

/// An email's local part: RFC 5322's dot-atom, up to three atoms of up to 16 characters.
const LOCAL: &str = r"[a-z0-9!#$%&'*+/=?^_`{|}~-]{1,16}(\.[a-z0-9!#$%&'*+/=?^_`{|}~-]{1,16}){0,2}";

/// The most characters an email has, as a forward or reverse path allows.
pub(crate) const MOST_EMAIL: usize = 254;

/// A URL's path segment: unreserved and sub-delimiters, `:` and `@`, never `.` or `..`.
const SEGMENT: &str = "[A-Za-z0-9_~!$&'()*+,;=:@-][A-Za-z0-9._~!$&'()*+,;=:@-]{0,11}";

/// A URL's query: as a segment's characters, `/` and `?`, but `'`, which a parser escapes.
const QUERY: &str = "[A-Za-z0-9._~!$&()*+,;=:@/?-]{0,16}";

/// A URL's fragment: as a query's, and `'`.
const FRAGMENT: &str = "[A-Za-z0-9._~!$&'()*+,;=:@/?-]{0,16}";

/// The IP addresses [`ip_addresses`] draws as edges, version 4 first: unspecified, loopback,
/// broadcast, the private ranges, link-local, shared address space, multicast, then version 6's
/// unspecified, loopback, link-local, documentation, multicast and IPv4-mapped forms.
pub(crate) const IP_EDGES: [IpAddr; 15] = [
    version_4(0, 0, 0, 0),
    version_4(127, 0, 0, 1),
    version_4(255, 255, 255, 255),
    version_4(10, 0, 0, 1),
    version_4(172, 16, 0, 1),
    version_4(192, 168, 0, 1),
    version_4(169, 254, 0, 1),
    version_4(100, 64, 0, 1),
    version_4(224, 0, 0, 1),
    version_6([0, 0, 0, 0, 0, 0, 0, 0]),
    version_6([0, 0, 0, 0, 0, 0, 0, 1]),
    version_6([0xfe80, 0, 0, 0, 0, 0, 0, 1]),
    version_6([0x2001, 0xdb8, 0, 0, 0, 0, 0, 1]),
    version_6([0xff02, 0, 0, 0, 0, 0, 0, 1]),
    version_6([0, 0, 0, 0, 0, 0xffff, 0x7f00, 1]),
];

/// The version 4 address `a.b.c.d`.
const fn version_4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(a, b, c, d))
}

/// The version 6 address of `groups`, kept as version 6 when it maps a version 4 one.
const fn version_6(groups: [u16; 8]) -> IpAddr {
    let [a, b, c, d, e, f, g, h] = groups;
    IpAddr::V6(Ipv6Addr::new(a, b, c, d, e, f, g, h))
}

/// What a domain of one's own is made from: a function of the source.
type Drawn<T> = fn(&mut Source) -> T;

/// An IP address of either version, drawn as one or the other.
type EitherVersion = OneOf<(Named<Drawn<IpAddr>>, Named<Drawn<IpAddr>>)>;

/// The host names [`domains`] draws: under the common top-level domains, with edges.
type CommonHosts = Edges<Hosts<Elements<&'static str>, &'static str>, String>;

/// IP addresses, `std::net::IpAddr`: version 4 first, then version 6, each address's parts drawn
/// as numbers. Edges include loopback, the private, link-local, shared and multicast ranges, the
/// documentation range and an IPv4-mapped address, kept as version 6. A counterexample shrinks
/// toward 0.0.0.0.
///
/// # Examples
///
/// ```
/// use std::net::IpAddr;
///
/// use proptastic::for_all;
/// use proptastic::internet::ip_addresses;
///
/// for_all(ip_addresses())
///     .id("an_address_comes_back_from_its_text")
///     .check(|address| assert_eq!(address.to_string().parse::<IpAddr>().unwrap(), address));
/// ```
pub fn ip_addresses() -> IpAddresses {
    let fours: Drawn<IpAddr> = |source| {
        let part = integers::<u8>().without_widths();
        let [a, b, c, d] = [(); 4].map(|()| source.draw(&part));
        version_4(a, b, c, d)
    };
    let sixes: Drawn<IpAddr> = |source| {
        let group = integers::<u16>().without_widths();
        version_6([(); 8].map(|()| source.draw(&group)))
    };
    IpAddresses(one_of((domain(fours), domain(sixes))).edges(IP_EDGES))
}

/// IP addresses: made by [`ip_addresses`].
pub struct IpAddresses(Edges<EitherVersion, IpAddr>);

impl Domain<IpAddr> for IpAddresses {
    fn draw(&self, source: &mut Source) -> IpAddr {
        self.0.draw(source)
    }
}

/// Host names, RFC 1123's: one to three labels of letters, digits and hyphens, then a top-level
/// domain, `com`, `org`, `net`, `io`, `dev` or the reserved `example`, at most 253 characters,
/// lower case. Edges include a 63-character label, a label of digits only and an
/// internationalized name's `xn--` form. A counterexample shrinks toward `a.com`.
///
/// # Examples
///
/// ```
/// use proptastic::for_all;
/// use proptastic::internet::domains;
///
/// for_all(domains())
///     .id("a_host_name_s_labels_are_63_characters_at_most")
///     .check(|host| assert!(host.split('.').all(|label| (1..=63).contains(&label.len()))));
/// ```
pub fn domains() -> CommonHosts {
    domains_under(elements(TOP_LEVEL)).edges([
        "0.com".to_string(),
        "a-b.com".to_string(),
        "xn--bcher-kva.example".to_string(),
        format!("{}.com", "a".repeat(63)),
        "a.b.c.org".to_string(),
    ])
}

/// Host names as [`domains`] draws them, under the top-level domains `top_level` draws, dropping
/// leading labels to keep within 253 characters: `domains_under(elements(["test"]))`. Java's
/// `domains(topLevel)`: Rust has no overloads, so it has a name of its own (R4).
pub fn domains_under<S: AsRef<str>, D: IntoDomain<S>>(top_level: D) -> Hosts<D::Domain, S> {
    Hosts {
        top_level: top_level.into_domain(),
        labels: lists(strings().matching(LABEL)).of_size(at_most(3)),
        drawn: PhantomData,
    }
}

/// Host names: made by [`domains`] and [`domains_under`].
pub struct Hosts<D, S> {
    top_level: D,
    labels: Lists<Matching>,
    drawn: PhantomData<fn() -> S>,
}

impl<S: AsRef<str>, D: Domain<S>> Domain<String> for Hosts<D, S> {
    fn draw(&self, source: &mut Source) -> String {
        let mut labels: Vec<String> = source.draw(&self.labels).into_iter().map(plain).collect();
        if labels.is_empty() {
            labels.push("a".to_string());
        }
        labels.push(source.draw(&self.top_level).as_ref().to_string());
        within_host(labels)
    }
}

/// `label`, with the `xn--` that marks an internationalized name made `xa--`: a drawn label isn't
/// one, and a parser checks a label that says it is.
fn plain(label: String) -> String {
    match label.strip_prefix("xn--") {
        Some(rest) => format!("xa--{rest}"),
        None => label,
    }
}

/// `labels` joined by dots, its leading labels dropped while it's longer than a host name may be
/// and more than one label stands before the top-level domain's.
fn within_host(labels: Vec<String>) -> String {
    within(labels, MOST_HOST)
}

/// `labels` joined by dots, its leading labels dropped while it's longer than `most` and more than
/// one label stands before the top-level domain's.
fn within(mut labels: Vec<String>, most: usize) -> String {
    let mut host = labels.join(".");
    while host.len() > most && labels.len() > 2 {
        labels.remove(0);
        host = labels.join(".");
    }
    host
}

/// `host`, its leading labels dropped as [`within_host`] drops them, until an email at it has
/// room for `@` and one character of local part.
fn host_within_email(host: &str) -> String {
    within(
        host.split('.').map(str::to_string).collect(),
        MOST_EMAIL - 2,
    )
}

/// Email addresses that RFC 5322's dot-atom and HTML's valid email address both accept: a local
/// part of letters, digits and ``!#$%&'*+/=?^_`{|}~-`` in up to three atoms between dots, then `@`
/// and a host name as [`domains`] draws it. No quoted local part, comment or address literal,
/// which many validators refuse. At most 254 characters. A counterexample shrinks toward
/// `a@a.com`.
///
/// # Examples
///
/// ```
/// use proptastic::for_all;
/// use proptastic::internet::emails;
///
/// for_all(emails())
///     .id("an_email_splits_at_its_last_at")
///     .check(|email| {
///         let (local, host) = email.rsplit_once('@').unwrap();
///         assert!(!local.is_empty() && host.contains('.'));
///     });
/// ```
pub fn emails() -> Edges<Emails<CommonHosts, String>, String> {
    emails_at(domains()).edges([
        "a+tag@example.com".to_string(),
        "first.last@example.com".to_string(),
        "!#$%&'*+/=?^_`{|}~-@example.com".to_string(),
        "0@a.io".to_string(),
    ])
}

/// Email addresses as [`emails`] draws them, at the hosts `hosts` draws:
/// `emails_at(domains_under(elements(["test"])))`. A host too long to leave room for one
/// character of local part loses leading labels, as [`domains_under`] drops them, so the email
/// stays within 254 characters. Java's `emails(hosts)`: Rust has no overloads, so it has a name of
/// its own (R4).
pub fn emails_at<S: AsRef<str>, H: IntoDomain<S>>(hosts: H) -> Emails<H::Domain, S> {
    Emails {
        hosts: hosts.into_domain(),
        local: strings().matching(LOCAL),
        drawn: PhantomData,
    }
}

/// Email addresses: made by [`emails`] and [`emails_at`].
pub struct Emails<H, S> {
    hosts: H,
    local: Matching,
    drawn: PhantomData<fn() -> S>,
}

impl<S: AsRef<str>, H: Domain<S>> Domain<String> for Emails<H, S> {
    fn draw(&self, source: &mut Source) -> String {
        let local = source.draw(&self.local);
        let host = host_within_email(source.draw(&self.hosts).as_ref());
        format!("{}@{host}", local_within(&local, &host))
    }
}

/// As much of `local` as leaves room for `@` and `host` in an email, but at least its first
/// character, and never ending in a dot, which ends no dot-atom.
fn local_within<'a>(local: &'a str, host: &str) -> &'a str {
    let room = MOST_EMAIL.saturating_sub(host.len() + 1).max(1);
    local[..room.min(local.len())].trim_end_matches('.')
}

/// Absolute `https` and `http` URLs in RFC 3986's form that a WHATWG URL parser leaves as they
/// are: a host as [`domains`] draws it, a port only when it isn't the scheme's own, a path of up
/// to three segments, never `.` or `..`, then an optional query and fragment. A counterexample
/// shrinks toward `https://a.com/`.
///
/// # Examples
///
/// ```
/// use proptastic::for_all;
/// use proptastic::internet::urls;
///
/// for_all(urls())
///     .id("a_url_is_http_or_https")
///     .check(|url| assert!(url.starts_with("https://") || url.starts_with("http://")));
/// ```
pub fn urls() -> Urls<CommonHosts, String> {
    urls_at(domains())
}

/// URLs as [`urls`] draws them, at the hosts `hosts` draws:
/// `urls_at(domains_under(elements(["test"])))`. Java's `urls(hosts)`: Rust has no overloads, so
/// it has a name of its own (R4).
pub fn urls_at<S: AsRef<str>, H: IntoDomain<S>>(hosts: H) -> Urls<H::Domain, S> {
    Urls {
        hosts: hosts.into_domain(),
        schemes: elements(["https", "http"]),
        ports: optionals(
            integers::<u16>()
                .without_widths()
                .at_least(1)
                .at_most(65_534),
        ),
        path: lists(strings().matching(SEGMENT)).of_size(at_most(3)),
        query: optionals(strings().matching(QUERY)),
        fragment: optionals(strings().matching(FRAGMENT)),
        drawn: PhantomData,
    }
}

/// URLs: made by [`urls`] and [`urls_at`].
pub struct Urls<H, S> {
    hosts: H,
    schemes: Elements<&'static str>,
    ports: Optionals<Integers<u16>>,
    path: Lists<Matching>,
    query: Optionals<Matching>,
    fragment: Optionals<Matching>,
    drawn: PhantomData<fn() -> S>,
}

impl<S: AsRef<str>, H: Domain<S>> Domain<String> for Urls<H, S> {
    fn draw(&self, source: &mut Source) -> String {
        let scheme = source.draw(&self.schemes);
        let mut url = format!("{scheme}://{}", source.draw(&self.hosts).as_ref());
        if let Some(port) = source.draw(&self.ports) {
            let _ = write!(url, ":{}", other_than_own(scheme, port));
        }
        url.push('/');
        url.push_str(&source.draw(&self.path).join("/"));
        if let Some(query) = source.draw(&self.query) {
            url.push('?');
            url.push_str(&query);
        }
        if let Some(fragment) = source.draw(&self.fragment) {
            url.push('#');
            url.push_str(&fragment);
        }
        url
    }
}

/// `port`, one of 1 to 65534, made one of 1 to 65535 other than `scheme`'s own: those from the
/// scheme's own on move up by one.
fn other_than_own(scheme: &str, port: u16) -> u16 {
    let own = if scheme == "https" { 443 } else { 80 };
    if port >= own { port + 1 } else { port }
}

#[cfg(test)]
mod tests;
