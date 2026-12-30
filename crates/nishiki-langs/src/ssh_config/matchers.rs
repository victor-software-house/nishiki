//! The matchers: for each regular expression of the SSH Config grammar, the
//! function that decides whether it matches at a position and where.
//! A matcher records the capture groups the grammar names with
//! [`Lexer::capture`]. The engine names them.

use super::{engine::Lexer, grammar::Pattern};
use crate::classes;

/// Every keyword in `patterns[0]` of `ssh-config.json`, sorted in ASCII byte
/// order for binary search.
/// Keeps Shiki's `CientAliveCountMax` and `CientAliveInterval` spellings.
const KEYWORDS: &[&[u8]] = &[
    b"AcceptEnv",
    b"AddKeysToAgent",
    b"AddressFamily",
    b"AllowAgentForwarding",
    b"AllowGroups",
    b"AllowStreamLocalForwarding",
    b"AllowTcpForwarding",
    b"AllowUsers",
    b"AuthenticationMethods",
    b"AuthorizedKeysCommand",
    b"AuthorizedKeysCommandUser",
    b"AuthorizedKeysFile",
    b"AuthorizedPrincipalsCommand",
    b"AuthorizedPrincipalsCommandUser",
    b"AuthorizedPrincipalsFile",
    b"Banner",
    b"BatchMode",
    b"BindAddress",
    b"BindInterface",
    b"CanonicalDomains",
    b"CanonicalizeFallbackLocal",
    b"CanonicalizeHostname",
    b"CanonicalizeMaxDots",
    b"CanonicalizePermittedCNAMEs",
    b"CertificateFile",
    b"ChallengeResponseAuthentication",
    b"CheckHostIP",
    b"ChrootDirectory",
    b"CientAliveCountMax",
    b"CientAliveInterval",
    b"Cipher",
    b"Ciphers",
    b"ClearAllForwardings",
    b"Compression",
    b"CompressionLevel",
    b"ConnectTimeout",
    b"ConnectionAttempts",
    b"ControlMaster",
    b"ControlPath",
    b"ControlPersist",
    b"DenyGroups",
    b"DenyUsers",
    b"DisableForwarding",
    b"DynamicForward",
    b"EnableSSHKeysign",
    b"EscapeChar",
    b"ExitOnForwardFailure",
    b"ExposeAuthInfo",
    b"FingerprintHash",
    b"ForceCommand",
    b"ForwardAgent",
    b"ForwardX11",
    b"ForwardX11Timeout",
    b"ForwardX11Trusted",
    b"GSSAPIAuthentication",
    b"GSSAPICleanupCredentials",
    b"GSSAPIClientIdentity",
    b"GSSAPIDelegateCredentials",
    b"GSSAPIKeyExchange",
    b"GSSAPIRenewalForcesRekey",
    b"GSSAPIServerIdentity",
    b"GSSAPIStrictAcceptorCheck",
    b"GSSAPITrustDns",
    b"GatewayPorts",
    b"GlobalKnownHostsFile",
    b"HashKnownHosts",
    b"HostCertificate",
    b"HostKey",
    b"HostKeyAgent",
    b"HostKeyAlgorithms",
    b"HostKeyAlias",
    b"HostName",
    b"HostbasedAcceptedKeyTypes",
    b"HostbasedAuthentication",
    b"HostbasedKeyTypes",
    b"HostbasedUsesNameFromPacketOnly",
    b"IPQoS",
    b"IdentitiesOnly",
    b"IdentityAgent",
    b"IdentityFile",
    b"IgnoreRhosts",
    b"IgnoreUnknown",
    b"IgnoreUserKnownHosts",
    b"Include",
    b"KbdInteractiveAuthentication",
    b"KbdInteractiveDevices",
    b"KerberosAuthentication",
    b"KerberosGetAFSToken",
    b"KerberosOrLocalPasswd",
    b"KerberosTicketCleanup",
    b"KexAlgorithms",
    b"ListenAddress",
    b"LocalCommand",
    b"LocalForward",
    b"LogLevel",
    b"LoginGraceTime",
    b"MACs",
    b"Match",
    b"MaxAuthTries",
    b"MaxSessions",
    b"MaxStartups",
    b"NoHostAuthenticationForLocalhost",
    b"NumberOfPasswordPrompts",
    b"PKCS11Provider",
    b"PasswordAuthentication",
    b"PermitEmptyPasswords",
    b"PermitLocalCommand",
    b"PermitOpen",
    b"PermitRootLogin",
    b"PermitTTY",
    b"PermitTunnel",
    b"PermitUserEnvironment",
    b"PermitUserRC",
    b"PidFile",
    b"Port",
    b"PreferredAuthentications",
    b"PrintLastLog",
    b"PrintMotd",
    b"Protocol",
    b"ProxyCommand",
    b"ProxyJump",
    b"ProxyUseFdpass",
    b"PubkeyAcceptedKeyTypes",
    b"PubkeyAuthentication",
    b"RDomain",
    b"RSAAuthentication",
    b"RekeyLimit",
    b"RemoteCommand",
    b"RemoteForward",
    b"RequestTTY",
    b"RevokedHostKeys",
    b"RevokedKeys",
    b"RhostsRSAAuthentication",
    b"SendEnv",
    b"ServerAliveCountMax",
    b"ServerAliveInterval",
    b"StreamLocalBindMask",
    b"StreamLocalBindUnlink",
    b"StrictHostKeyChecking",
    b"StrictModes",
    b"Subsystem",
    b"SyslogFacility",
    b"TCPKeepAlive",
    b"TrustedUserCAKeys",
    b"Tunnel",
    b"TunnelDevice",
    b"UpdateHostKeys",
    b"UseBlacklistedKeys",
    b"UseDNS",
    b"UseKeychain",
    b"UsePAM",
    b"UsePrivilegedPort",
    b"User",
    b"UserKnownHostsFile",
    b"VerifyHostKeyDNS",
    b"VersionAddendum",
    b"VisualHostKey",
    b"X11DisplayOffset",
    b"X11Forwarding",
    b"X11UseLocalhost",
    b"XAuthLocation",
];

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`, and where its match ends.
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::RootAt0 => self.match_keyword(p),
            Pattern::RootAt1 => self.match_leading_comment(p, b"#"),
            Pattern::RootAt1End | Pattern::RootAt2End => (!self.at_g(p)).then_some(p),
            Pattern::RootAt1At0 => self.starts(p, b"#").then_some(p + 1),
            Pattern::RootAt1At0End | Pattern::RootAt2At0End => {
                (p == self.lim() && self.nl).then_some(p + 1)
            }
            Pattern::RootAt2 => self.match_leading_comment(p, b"//"),
            Pattern::RootAt2At0 => self.starts(p, b"//").then_some(p + 2),
            Pattern::RootAt3 => self.match_host(p),
            Pattern::RootAt4 => self.match_ipv4(p),
            Pattern::RootAt5 => self.match_integer(p),
            Pattern::RootAt6 => self.match_bool(p),
            Pattern::RootAt7 => self.match_constant(p),
        }
    }

    /// Whether `p` sits at the start of a word (preceded by no `\w` char).
    fn at_word_start(&self, p: usize) -> bool {
        self.char_before(p).is_none_or(|c| !classes::is_word(c))
    }

    /// Whether `p` sits at the end of a word (followed by no `\w` char).
    fn at_word_end(&self, p: usize) -> bool {
        self.char_at(p).is_none_or(|(c, _)| !classes::is_word(c))
    }

    /// Matches `\b(<keyword>)\b` against [`KEYWORDS`].
    fn match_keyword(&self, p: usize) -> Option<usize> {
        if !self.s.get(p).is_some_and(u8::is_ascii_uppercase) || !self.at_word_start(p) {
            return None;
        }
        let end = self.skip(p, |b| b.is_ascii_alphanumeric());
        (self.at_word_end(end) && KEYWORDS.binary_search(&self.text(p, end)).is_ok()).then_some(end)
    }

    /// Matches `(^[\t ]+)?(?=<marker>)` at `p`.
    fn match_leading_comment(&mut self, p: usize, marker: &[u8]) -> Option<usize> {
        if p == 0 {
            let end = self.skip(0, |b| matches!(b, b' ' | b'\t'));
            if self.starts(end, marker) {
                if end > 0 {
                    self.capture(1, 0, end);
                }
                return Some(end);
            }
            None
        } else {
            self.starts(p, marker).then_some(p)
        }
    }

    /// Matches `(?:^|[\t ])(Host)\s+((.*))$` at `p`.
    fn match_host(&mut self, p: usize) -> Option<usize> {
        let host_start = if p == 0 && self.starts(0, b"Host") {
            0
        } else if self.s.get(p).is_some_and(|&b| matches!(b, b' ' | b'\t'))
            && self.starts(p + 1, b"Host")
        {
            p + 1
        } else {
            return None;
        };
        let host_end = host_start + 4;
        let ws_end = self.skip_spaces(host_end);
        let lim = self.lim();
        let (body_start, match_end) = match (ws_end < lim, ws_end > host_end, self.nl) {
            (true, true, _) => (ws_end, lim),
            (false, _, true) => (lim + 1, lim + 1),
            (false, true, false) => (lim, lim),
            _ => return None,
        };
        self.capture(1, host_start, host_end);
        self.capture(2, body_start, match_end);
        self.capture(3, body_start, match_end);
        Some(match_end)
    }

    /// Skips a run of Unicode `\s` characters starting at `p`.
    fn skip_spaces(&self, p: usize) -> usize {
        let mut i = p;
        while let Some((c, next)) = self.char_at(i) {
            if classes::is_space(c) {
                i = next;
            } else {
                break;
            }
        }
        self.spend(i - p);
        i
    }

    /// Matches `\b(25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)(?:\.(...)){3}\b`.
    fn match_ipv4(&self, p: usize) -> Option<usize> {
        if !self.s.get(p).is_some_and(u8::is_ascii_digit) || !self.at_word_start(p) {
            return None;
        }
        let mut i = self.scan_octet(p)?;
        for _ in 0..3 {
            if self.s.get(i) != Some(&b'.') {
                self.spend(i - p);
                return None;
            }
            i = self.scan_octet(i + 1)?;
        }
        self.spend(i - p);
        self.at_word_end(i).then_some(i)
    }

    /// Scans one IPv4 octet `25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?` at `p`.
    fn scan_octet(&self, p: usize) -> Option<usize> {
        let end = self.skip(p, |b| b.is_ascii_digit());
        let bytes = self.text(p, end);
        let valid = matches!(
            bytes,
            [_] | [_, _] | [b'0' | b'1', _, _] | [b'2', b'0'..=b'4', _] | [b'2', b'5', b'0'..=b'5']
        );
        valid.then_some(end)
    }

    /// Matches `\b[0-9]+\b` at `p`.
    fn match_integer(&self, p: usize) -> Option<usize> {
        if !self.s.get(p).is_some_and(u8::is_ascii_digit) || !self.at_word_start(p) {
            return None;
        }
        let end = self.skip(p, |b| b.is_ascii_digit());
        self.at_word_end(end).then_some(end)
    }

    /// Matches `\b(yes|no)\b` at `p`.
    fn match_bool(&self, p: usize) -> Option<usize> {
        if !self.at_word_start(p) {
            return None;
        }
        let len = if self.starts(p, b"yes") {
            3
        } else if self.starts(p, b"no") {
            2
        } else {
            return None;
        };
        self.at_word_end(p + len).then_some(p + len)
    }

    /// Matches `\b[A-Z_]+\b` at `p`.
    fn match_constant(&self, p: usize) -> Option<usize> {
        if !self
            .s
            .get(p)
            .is_some_and(|&b| b.is_ascii_uppercase() || b == b'_')
            || !self.at_word_start(p)
        {
            return None;
        }
        let end = self.skip(p, |b| b.is_ascii_uppercase() || b == b'_');
        self.at_word_end(end).then_some(end)
    }
}
