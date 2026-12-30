//! Static keyword, capability, and section tables for the Systemd lexer.

/// Deprecated directive keys (`RootAt1`), longest prefix first where needed.
pub(super) const DEPRECATED_KEYS: &[&[u8]] = &[
    b"InaccessableDirectories",
    b"InaccessibleDirectories",
    b"ReadOnlyDirectories",
    b"ReadWriteDirectories",
    b"Capabilities",
    b"TableId",
    b"UseDomainName",
    b"IPv6AcceptRouterAdvertisements",
    b"SysVStartPriority",
    b"StartLimitInterval",
    b"RequiresOverridable",
    b"RequisiteOverridable",
    b"PropagateReloadTo",
    b"PropagateReloadFrom",
    b"OnFailureIsolate",
    b"BindTo",
];

/// Capability directive keys (`RootAt4`).
pub(super) const CAPABILITY_KEYS: &[&[u8]] = &[
    b"CapabilityBoundingSet",
    b"AmbientCapabilities",
    b"AddCapability",
    b"DropCapability",
];

/// Exec directive keys (`RootAt7`), longer prefixes first.
pub(super) const EXEC_KEYS: &[&[u8]] = &[
    b"ExecStartPre",
    b"ExecStartPost",
    b"ExecStart",
    b"ExecReload",
    b"ExecStopPost",
    b"ExecStop",
];

/// Boolean keywords (`BooleansAt0`).
pub(super) const BOOLEANS: &[&[u8]] = &[b"true", b"false", b"on", b"off", b"yes", b"no"];

/// Calendar shorthands (`CalendarShorthandsAt0`).
pub(super) const CALENDAR_SHORTHANDS: &[&[u8]] = &[
    b"minutely",
    b"hourly",
    b"daily",
    b"monthly",
    b"weekly",
    b"quarterly",
    b"semiannually",
];

/// Restart option keywords (`RestartOptionsAt0`).
pub(super) const RESTART_OPTIONS: &[&[u8]] = &[
    b"no",
    b"always",
    b"on-success",
    b"on-failure",
    b"on-abnormal",
    b"on-abort",
    b"on-watchdog",
];

/// Type option keywords (`TypeOptionsAt0`), longer prefixes before shorter.
pub(super) const TYPE_OPTIONS: &[&[u8]] = &[
    b"simple",
    b"exec",
    b"forking",
    b"oneshot",
    b"dbus",
    b"notify-reload",
    b"notify",
    b"idle",
    b"unicast",
    b"local",
    b"broadcast",
    b"anycast",
    b"multicast",
    b"blackhole",
    b"unreachable",
    b"prohibit",
    b"throw",
    b"nat",
    b"xresolve",
    b"ad-hoc",
    b"station",
    b"ap-vlan",
    b"ap",
    b"wds",
    b"monitor",
    b"mesh-point",
    b"p2p-client",
    b"p2p-go",
    b"p2p-device",
    b"ocb",
    b"nan",
];

/// Linux capability names after `CAP_`, sorted for binary search.
pub(super) const CAPABILITIES: &[&[u8]] = &[
    b"AUDIT_CONTROL",
    b"AUDIT_READ",
    b"AUDIT_WRITE",
    b"BLOCK_SUSPEND",
    b"BPF",
    b"CHECKPOINT_RESTORE",
    b"CHOWN",
    b"DAC_OVERRIDE",
    b"DAC_READ_SEARCH",
    b"FOWNER",
    b"FSETID",
    b"IPC_LOCK",
    b"IPC_OWNER",
    b"KILL",
    b"LEASE",
    b"LINUX_IMMUTABLE",
    b"MAC_ADMIN",
    b"MAC_OVERRIDE",
    b"MKNOD",
    b"NET_ADMIN",
    b"NET_BIND_SERVICE",
    b"NET_BROADCAST",
    b"NET_RAW",
    b"PERFMON",
    b"SETFCAP",
    b"SETGID",
    b"SETPCAP",
    b"SETUID",
    b"SYSLOG",
    b"SYS_ADMIN",
    b"SYS_BOOT",
    b"SYS_CHROOT",
    b"SYS_MODULE",
    b"SYS_NICE",
    b"SYS_PACCT",
    b"SYS_PTRACE",
    b"SYS_RAWIO",
    b"SYS_RESOURCE",
    b"SYS_TIME",
    b"SYS_TTY_CONFIG",
    b"WAKE_ALARM",
];

/// Known section names (`SectionsAt0`), sorted for binary search.
/// Includes both `Time` and `Timer` to match the grammar's `Timer??`.
pub(super) const KNOWN_SECTIONS: &[&[u8]] = &[
    b"Address",
    b"Automount",
    b"BFIFO",
    b"BandMultiQueueing",
    b"BareUDP",
    b"BatmanAdvanced",
    b"Bond",
    b"Bridge",
    b"BridgeFDB",
    b"BridgeMDB",
    b"BridgeVLAN",
    b"CAKE",
    b"CAN",
    b"ClassfulMultiQueueing",
    b"Container",
    b"Content",
    b"ControlledDelay",
    b"Coredump",
    b"D-BUS Service",
    b"DHCP",
    b"DHCPPrefixDelegation",
    b"DHCPServer",
    b"DHCPServerStaticLease",
    b"DHCPv4",
    b"DHCPv6",
    b"DHCPv6PrefixDelegation",
    b"DeficitRoundRobinScheduler",
    b"DeficitRoundRobinSchedulerClass",
    b"Distribution",
    b"EnhancedTransmissionSelection",
    b"Exec",
    b"FairQueueing",
    b"FairQueueingControlledDelay",
    b"Feature",
    b"Files",
    b"FlowQueuePIE",
    b"FooOverUDP",
    b"GENEVE",
    b"GenericRandomEarlyDetection",
    b"HeavyHitterFilter",
    b"HierarchyTokenBucket",
    b"HierarchyTokenBucketClass",
    b"Home",
    b"IOCost",
    b"IPVLAN",
    b"IPVTAP",
    b"IPoIB",
    b"IPv6AcceptRA",
    b"IPv6AddressLabel",
    b"IPv6PREF64Prefix",
    b"IPv6Prefix",
    b"IPv6PrefixDelegation",
    b"IPv6RoutePrefix",
    b"IPv6SendRA",
    b"Image",
    b"Install",
    b"Journal",
    b"Kube",
    b"L2TP",
    b"L2TPSession",
    b"LLDP",
    b"Link",
    b"Login",
    b"MACVLAN",
    b"MACVTAP",
    b"MACsec",
    b"MACsecReceiveAssociation",
    b"MACsecReceiveChannel",
    b"MACsecTransmitAssociation",
    b"Manager",
    b"Match",
    b"Mount",
    b"Neighbor",
    b"NetDev",
    b"Network",
    b"NetworkEmulator",
    b"NextHop",
    b"OOM",
    b"Output",
    b"PFIFO",
    b"PFIFOFast",
    b"PFIFOHeadDrop",
    b"PIE",
    b"PStore",
    b"Packages",
    b"Partition",
    b"Path",
    b"Peer",
    b"Pod",
    b"QDisc",
    b"Quadlet",
    b"QuickFairQueueing",
    b"QuickFairQueueingClass",
    b"Remote",
    b"Resolve",
    b"Route",
    b"RoutingPolicyRule",
    b"SR-IOV",
    b"Scope",
    b"Service",
    b"Sleep",
    b"Socket",
    b"Source",
    b"StochasticFairBlue",
    b"StochasticFairnessQueueing",
    b"Swap",
    b"Tap",
    b"Target",
    b"Time",
    b"Timer",
    b"TokenBucketFilter",
    b"TrafficControlQueueingDiscipline",
    b"Transfer",
    b"TrivialLinkEqualizer",
    b"Tun",
    b"Tunnel",
    b"UKI",
    b"Unit",
    b"Upload",
    b"VLAN",
    b"VRF",
    b"VXCAN",
    b"VXLAN",
    b"Volume",
    b"WLAN",
    b"WireGuard",
    b"WireGuardPeer",
    b"Xfrm",
];

/// Returns whether `a < b` lexicographically over bytes.
const fn bytes_lt(mut a: &[u8], mut b: &[u8]) -> bool {
    while let (Some((&x, a_rest)), Some((&y, b_rest))) = (a.split_first(), b.split_first()) {
        if x != y {
            return x < y;
        }
        a = a_rest;
        b = b_rest;
    }
    a.is_empty() && !b.is_empty()
}

/// Returns whether `table` is strictly ascending for `binary_search`.
const fn is_strictly_sorted(table: &[&[u8]]) -> bool {
    let Some((mut prev, mut rest)) = table.split_first() else {
        return true;
    };
    while let Some((next, tail)) = rest.split_first() {
        if !bytes_lt(prev, next) {
            return false;
        }
        prev = next;
        rest = tail;
    }
    true
}

const _: () = {
    assert!(
        is_strictly_sorted(CAPABILITIES),
        "CAPABILITIES must stay sorted for binary_search"
    );
    assert!(
        is_strictly_sorted(KNOWN_SECTIONS),
        "KNOWN_SECTIONS must stay sorted for binary_search"
    );
};
