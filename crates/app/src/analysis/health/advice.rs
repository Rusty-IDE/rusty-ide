//! How each kind of issue is solved. `of_infrastructure.rs` has the advice for files such as Terraform. The user reads it beside the issue, and the agent gets it with the request.

use super::of_infrastructure;

/// `kind` is how the core calls it.
pub fn how_to_fix(kind: &str) -> &'static str {
    match kind {
        "nested_complexity" => "Leave early in special cases, and move the innermost blocks into functions of their own.",
        "complex_conditional" => "Give the condition a name: a variable or a small function for each part of it. Remove double negations.",
        "god_class" => "Group its methods by the fields they use, and make a type of each group. Begin with its largest method.",
        "brain_method" => "Many files depend on it, so keep how it is called. Split what is inside into steps, and then move what belongs elsewhere.",
        "low_cohesion" => "Its methods form groups that share nothing. Make a type or a module of each group.",
        "bumpy_road" => "Each nested block is a task of its own. Move every one into a function with a name, so that only the calls are left.",
        "complex_method" => "Move each branch into a function that says what it does. Replace a long choice between values with a table or with types.",
        "large_method" => "Find its stages, such as check, gather, decide and write, and make a function of each. The old one only calls them in order.",
        "primitive_obsession" => "Put values that travel together into a type with a name. Give numbers and texts with a meaning a type of their own.",
        "swallowed_error" => "Decide what the failure means here: handle it, or pass it on. When it really does not matter, say why in a comment.",
        "panic_prone" => "Return the error, and let the caller decide. Only what can never happen may end the program, with a word about why.",
        "duplicated_code" => "Move what is the same into one function that all copies call. Look first whether a mistake was corrected in only one of them.",
        "untested_code" => "Write tests for the main paths and for what can go wrong, in a file named after this one. Begin with the function that branches most.",
        "test_without_assertions" => "Check what the code returns or changes. A test that only runs it passes whatever the code does.",
        "skipped_tests" => "Repair each skipped test or delete it. When one cannot run yet, write down why and until when.",
        "change_entropy" => "It changes together with many others, a little each time. Find what they share, and put that in one place.",
        "co_change_scatter" => "When it changes, many others have to change too. Find what they all know, such as a format or a rule, and let one module own it.",
        "churn_risk" => "It is rewritten again and again. Find the part that keeps changing, and separate it from the part that stays.",
        "prior_defect" => "Mistakes were corrected here again and again. Look at those corrections, find what makes this code fragile, and test exactly that.",
        "ownership_risk" | "developer_congestion" => "Many people change it, and nobody knows all of it. Split it by topic, and make clear with types and tests what must stay true.",
        "knowledge_loss" => "Who knew it best has not worked on it for long. Write down what it does and why, and fix its behaviour with tests.",
        _ => of_infrastructure::how_to_fix(kind).unwrap_or(
            "Simplify the code in these lines until the numbers are below their limits.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use rusty_code_health::registry;

    use super::how_to_fix;

    #[test]
    fn there_is_advice_for_every_kind() {
        for kind in registry() {
            assert_ne!(
                how_to_fix(kind.id()),
                how_to_fix("another"),
                "{}",
                kind.id()
            );
        }
    }
}
