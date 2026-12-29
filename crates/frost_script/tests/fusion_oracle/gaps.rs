//! What a whole action game asked for and Fusion had not, against .NET (`gaps.cs`).

/// The maths every machine agrees on (`CopySign`, `Round` by a rule and to places,
/// `FusedMultiplyAdd` and their kin: 16 ways of a `double` and of a `float`, 10,240 numbers
/// each, half of them edges), patterns of any value (asked for once, named beside a test,
/// into an object's fields, a tuple's items and what may be none), numbers laid out by
/// `0`, `#` and `,` (ten sets of formats, 2,560 of each kind of number), and places counted
/// from the end and parts of a text, an array and a span: Fusion's module in node gives what
/// .NET gives, call by call, and stops on .NET's line for less than no places and a part
/// that is not there.
#[cfg(feature = "dotnet")]
#[test]
fn exact_maths_patterns_of_any_value_and_laid_out_numbers_are_dotnet_s_to_the_last_bit() {
    use super::{here, walk};
    let Some((out, walked)) = walk("gaps-walk") else { return };
    let source = here().join("gaps.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("gaps.ir"), &[]);
    assert!(finished, "{said}");
    let sources = format!("{source}+{}", here().join("RunGaps.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    assert_eq!(dotnet.lines().filter(|line| line.starts_with("gaps_")).count(), 1948, "{dotnet}");
    let trees = std::fs::read_to_string(out.join("gaps.ir")).unwrap();
    if let Some(counted) = super::flow::held_to_dotnet(&dotnet, "gaps_", &trees, &out) {
        assert_eq!(counted, (79, 0));
    }
    std::fs::remove_dir_all(out).unwrap();
}
