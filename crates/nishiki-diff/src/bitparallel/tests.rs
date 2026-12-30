use alloc::vec;
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

use rstest::rstest;

use super::bitparallel_lcs;
use crate::hunk::EditOp;

/// Reference dynamic programming longest common subsequence (LCS) length.
fn reference_lcs_len(a: &[u32], b: &[u32]) -> usize {
    let cols = b.len() + 1;
    let mut dp = vec![0_usize; (a.len() + 1) * cols];
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let val = if a.get(i - 1) == b.get(j - 1) {
                dp.get((i - 1) * cols + (j - 1)).copied().unwrap_or(0) + 1
            } else {
                let up = dp.get((i - 1) * cols + j).copied().unwrap_or(0);
                let left = dp.get(i * cols + (j - 1)).copied().unwrap_or(0);
                up.max(left)
            };
            if let Some(slot) = dp.get_mut(i * cols + j) {
                *slot = val;
            }
        }
    }
    dp.last().copied().unwrap_or(0)
}

fn apply_edits(old_ids: &[u32], new_ids: &[u32], ops: &[EditOp]) -> (Vec<u32>, Vec<u32>) {
    let mut rec_old = Vec::new();
    let mut rec_new = Vec::new();
    let mut oi = 0_usize;
    let mut ni = 0_usize;
    for &op in ops {
        match op {
            EditOp::Equal => {
                assert_eq!(old_ids.get(oi), new_ids.get(ni), "Equal mismatch");
                if let Some(&v) = old_ids.get(oi) {
                    rec_old.push(v);
                    rec_new.push(v);
                }
                oi += 1;
                ni += 1;
            }
            EditOp::Delete => {
                if let Some(&v) = old_ids.get(oi) {
                    rec_old.push(v);
                }
                oi += 1;
            }
            EditOp::Insert => {
                if let Some(&v) = new_ids.get(ni) {
                    rec_new.push(v);
                }
                ni += 1;
            }
        }
    }
    (rec_old, rec_new)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExpectedPath {
    Handled,
    Fallback,
}

#[rstest]
#[case::len_0(0, 0, ExpectedPath::Handled)]
#[case::len_1(1, 1, ExpectedPath::Handled)]
#[case::len_2(2, 2, ExpectedPath::Handled)]
#[case::len_31(31, 31, ExpectedPath::Handled)]
#[case::len_32(32, 32, ExpectedPath::Handled)]
#[case::len_63(63, 63, ExpectedPath::Handled)]
#[case::len_64(64, 64, ExpectedPath::Handled)]
#[case::len_65_falls_back(65, 65, ExpectedPath::Fallback)]
#[case::asymmetric_64_by_100(64, 100, ExpectedPath::Handled)]
#[case::asymmetric_100_by_64(100, 64, ExpectedPath::Handled)]
fn boundary_lengths_match_reference_lcs(
    #[case] old_len: usize,
    #[case] new_len: usize,
    #[case] expected: ExpectedPath,
) {
    let old_ids: Vec<u32> = (0..old_len)
        .map(|i| u32::try_from((i * 7 + 3) % 13).unwrap_or(0))
        .collect();
    let new_ids: Vec<u32> = (0..new_len)
        .map(|i| u32::try_from((i * 5 + 1) % 13).unwrap_or(0))
        .collect();

    let mut ops = Vec::new();
    let handled = bitparallel_lcs(&old_ids, &new_ids, &mut ops);
    let actual = if handled { ExpectedPath::Handled } else { ExpectedPath::Fallback };
    assert_eq!(actual, expected, "handled mismatch");

    if handled {
        let (rec_old, rec_new) = apply_edits(&old_ids, &new_ids, &ops);
        assert_eq!(rec_old, old_ids, "old reconstruction failed");
        assert_eq!(rec_new, new_ids, "new reconstruction failed");

        let eq_count = ops.iter().filter(|&&op| op == EditOp::Equal).count();
        assert_eq!(
            eq_count,
            reference_lcs_len(&old_ids, &new_ids),
            "LCS length mismatch"
        );
    }
}

#[rstest]
#[case::repeated_dense(&[0, 1, 0, 1, 0, 1, 2], &[1, 0, 2, 0, 1])]
#[case::all_identical(&[5, 5, 5, 5, 5], &[5, 5, 5])]
#[case::disjoint(&[0, 1, 2, 3], &[4, 5, 6, 7])]
#[case::sparse_high_ids(&[1000, 2000, 1000, 3000, 4000], &[2000, 4000, 1000, 3000])]
fn repeated_and_sparse_tokens_match_reference(#[case] old_ids: &[u32], #[case] new_ids: &[u32]) {
    let mut ops = Vec::new();
    assert!(bitparallel_lcs(old_ids, new_ids, &mut ops));
    let (rec_old, rec_new) = apply_edits(old_ids, new_ids, &ops);
    assert_eq!(rec_old, old_ids);
    assert_eq!(rec_new, new_ids);

    let eq_count = ops.iter().filter(|&&op| op == EditOp::Equal).count();
    assert_eq!(eq_count, reference_lcs_len(old_ids, new_ids));
}
