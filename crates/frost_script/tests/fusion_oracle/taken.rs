//! Structs copied out of memory of which a method uses some numbers (`taken.cs`;
//! `fusion/emit/taken.rs`), and values a loop over arrays names for one use
//! (`fusion/emit/wide/alone.rs`): what is left out changes no answer and no stop.
#[cfg(feature = "dotnet")]
#[test]
fn a_struct_of_which_some_numbers_are_loaded_is_the_whole_struct_to_dotnet() {
    super::linq::held("taken", &["--auto"], (333, 60));
}
