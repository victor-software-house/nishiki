# Nushell grammar coverage fixture

# Variable and constant declarations
let count = 42
mut total: int = 0
const PI: float = 3.14159
export const SCHEMA: list<record<name: string, "full name": string, 'tag': list<int>>> = []

# Aliases
alias ll = ls -la
export alias greet! = echo hello

# Functions with modifiers, parameters, defaults, completers, and in/out types
def greet [
    name: string@"complete-name"
    --loud(-l)
    --count(-c): int = 1 # default count
    ...rest: string
] -> string {
    echo $name
}

export def --env run-task --wrapped [
    target?: string@'complete-target'
    --mode = "fast"
] : [
    string -> int,
    list<int> -> record<ok: bool>
] {
    echo $target
}

def "quoted cmd" [] { true }
def 'single cmd' [] { false }
def `backtick cmd` [] { null }

# Extern declarations
extern git [--verbose(-v), ...args: string]
export extern "my tool" [input: path]

# Modules
module helpers {
    export def ping [] { "pong" }
}

export module utils {
    export const VERSION = "1.0"
}

# Use statements (simple, list, path, path list, bare)
use std
export use std log;
use "my mod" *
use 'my mod' 'sub cmd'
use std [log, "assert eq", 'assert ne', *]
export use std [
    # imported items
    math,
];
use ./local/mod.nu
export use ../parent/util.nu helper;
use "~/scripts/my mod.nu" *
use './dir/file.nu' 'my-fn'
use ./dir/mod.nu [
    # path list comment
    alpha,
    "beta item",
    'gamma item',
    *
]
export use # bare use fallback

# Pre-command environment assignments
FOO=bar BAZ="qux" echo $env.FOO

# For loops
for $i in 1..10 {
    echo $i
}
for item in [1, 2, 3] {
    print $item
}

# Control flow keywords
if true {
    1
} else if false {
    2
} else {
    3
}
while $count < 10 {
    break
}
loop {
    continue
}
try {
    return 1
}

# Numbers, datetimes, and binary literals
let dates = [
    2024-05-01,
    2024-05-01T12:30:45,
    2024-05-01T12:30:45.123Z,
    2024-05-01T12:30:45+02:00,
    2024-05-01T12:30:45+0200,
]
let nums = [
    42, -3.14, +1_000.5e-2, .5, 100ms, 250µs, 10kib, NaN, inf, infinity,
    0xff_00, 0o755, 0b1010_0101,
]
let bin = 0x[DE AD BE EF]
let range_inc = 1..10
let range_exc = 1..<10

# Operators (word and symbol)
let math_ops = 1 + 2 - 3 * 4 / 5 // 2 ** 3 mod 4
let logic_ops = ($a == $b and $c != $d) or (not ($a in $b)) xor ($a not-in $b)
let regex_ops = $s =~ "foo" and $s !~ "bar" and ($s starts-with "a") and ($s ends-with "z")
let bit_ops = $a bit-or $b bit-and $c bit-xor $d bit-shl 1 bit-shr 1
let coll_ops = $r has "k" and ($r not-has "x") and ($s like "a*") and ($s not-like "b*")
$total += 1
$total -= 1
$total *= 2
$total /= 2
$items ++= [1]

# Variables, internal variables, and field access
echo $nu.home-path $env.PATH $user.name."full name" ($rec).field."sub field"
let f1 = { a: ($rec).field."sub field", b: [1, 2].0, c: { x: 1 }.x }

# Strings, escapes, interpolations, and raw strings
let s_single = 'single quoted'
let s_backtick = `backtick string`
let s_double = "double \"quoted\" \n \t \u0041 \\"
let s_interp_d = $"interp \(escaped\) ($count + 1) \n"
let s_interp_s = $'single interp ($count)'
let s_raw = r#'raw 'string' with hashes'#
let s_raw_multi = r##'
    multiline raw '# text
'##

# Closures, records (all 5 key styles), tables, and spread
let closure = {|x: int, y = 2| $x + $y }
let rec = {
    bare_key: 1,
    "double key": 2,
    'single key': 3,
    $"interp ($k)": 4,
    $'single ($k)': 5,
    ...$other,
}
let tbl = [[a, b]; [1, 2], [...$row]]

# Builtins, ansi/char, and external commands
echo "hello" | str trim | into int
ansi green
char newline
polars selector by-name
attr complete external
^git status --short -b
^"my-cmd" arg
^'other-cmd' arg
^$"($cmd)" arg
^$'($cmd)' arg
my-custom-cmd --flag value
