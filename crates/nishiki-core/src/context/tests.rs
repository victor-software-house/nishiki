use super::{Halt, cut_tokens};
use crate::{Stack, Token};

struct Close {
    level: usize,
}

impl Halt for Close {
    fn first(&self, s: &[u8], from: usize, to: usize) -> Option<usize> {
        (from..=to).find(|&p| {
            s.get(p) == Some(&b']')
                && s.get(p + 1..p + 1 + self.level)
                    .is_some_and(|run| run.iter().all(|&b| b == b'='))
                && s.get(p + 1 + self.level) == Some(&b']')
        })
    }
}

fn at_lt(s: &[u8], p: usize) -> bool {
    s.get(p) == Some(&b'<')
}

fn first_of(halt: &dyn Halt, s: &[u8]) -> Option<usize> {
    halt.first(s, 0, s.len())
}

#[test]
fn a_function_and_a_halt_with_context_pass_as_one_type() {
    let s = b"a[b[1]] < ]=] ]]";
    assert_eq!(first_of(&at_lt, s), Some(8));
    assert_eq!(first_of(&Close { level: 1 }, s), Some(10));
    assert_eq!(first_of(&Close { level: 0 }, s), Some(5));
    assert!(Close { level: 1 }.holds(s, 10));
    assert!(!at_lt.holds(s, 0));
}

#[test]
fn a_cut_reads_the_host_tokens_of_its_line() {
    let token = |end| Token {
        end,
        stack: Stack(0),
    };
    let mut out = vec![token(9), token(3), token(8)];
    cut_tokens(&mut out, 1, 3);
    let ends: Vec<usize> = out.iter().map(|token| token.end).collect();
    assert_eq!(ends, [9, 3]);
}
