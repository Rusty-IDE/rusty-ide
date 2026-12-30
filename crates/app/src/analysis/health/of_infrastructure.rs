//! Names and advice for files such as Terraform and pipelines. The core has the rules.

use rusty_infra_analysis::InfraKind;

/// What the issues of a kind are about, by how their names in the core begin.
const TOPICS: [(&str, &str); 15] = [
    ("tf_", "Terraform"),
    ("tg_", "Terragrunt"),
    ("iac_", "Terraform"),
    ("gha_", "GitHub Actions"),
    ("gl_", "GitLab"),
    ("cci_", "CircleCI"),
    ("ci_", "Pipeline"),
    ("df_", "Docker"),
    ("compose_", "Compose"),
    ("k8s_", "Kubernetes"),
    ("ans_", "Ansible"),
    ("sh_", "Shell"),
    ("mk_", "Make"),
    ("sec_", "Security"),
    ("repo_", "Repository"),
];

const ADVICE: [(&str, &str); 54] = [
    ("tf_unpinned_provider", "Give the provider a version in `required_providers`, such as `~> 5.0`, and commit the lock file."),
    ("tf_unpinned_module", "Give the module a version, or `?ref=` with a tag or commit when it comes from Git."),
    ("tf_variable_hygiene", "Give every variable a type and a description, and a `validation` where only some values make sense."),
    ("tf_output_hygiene", "Add a description that says what the value is and who needs it."),
    ("tf_provisioner_use", "Use something that Terraform can plan: a resource of the provider, or the start script of the machine."),
    ("tf_unused_variable", "Delete the variable or use it. Whoever still sets it has to stop in the same change."),
    ("tf_unused_local", "Delete the value, or use it where it was meant to be used."),
    ("tf_unused_data_source", "Delete it or use it. An unused one still asks the provider at every plan."),
    ("tg_unpinned_source", "Add a tag or commit to the source, such as `?ref=v1.2.3`."),
    ("tg_missing_remote_state", "Add a `remote_state` block to the file that all units include, so that the state is shared and locked."),
    ("tg_dependency_cycle", "Move what both units need into a third one, or remove the dependency that is only there for the order."),
    ("tg_missing_dependency", "Correct the path so that it leads to a folder with a `terragrunt.hcl`, or add the missing unit."),
    ("tg_include_depth", "Let every unit include one shared file, so that a setting is found in one step."),
    ("iac_hardcoded_account", "Use a variable or ask the provider for the account, so that the same code runs in every account."),
    ("iac_missing_local_source", "Correct the path so that it leads to a module, or add the module. The path begins at the file that uses it."),
    ("sec_open_ingress", "Allow only the addresses or groups that need it, and put a load balancer in front of what is public."),
    ("sec_secret_literal", "Read it from the store for secrets of the platform. Replace the secret itself, because the history of Git still has it."),
    ("sec_committed_secret_file", "Take the file out of Git and out of its history, replace everything secret that was in it, and add it to `.gitignore`."),
    ("gha_unpinned_action", "Write the full commit of the version you looked at after the `@`, with the version in a comment."),
    ("gha_broad_permissions", "Set `permissions: contents: read` for the workflow, and allow more only in the jobs that need it."),
    ("gha_script_injection", "Put the value into `env:` and use it in the script as a quoted variable. Somebody else decides what is in it."),
    ("gha_pull_request_target_checkout", "Use `pull_request` to build the code of others. `pull_request_target` gives that code your secrets."),
    ("gha_missing_timeout", "Add `timeout-minutes` to the job, a little more than it usually takes."),
    ("gha_deprecated_runner", "Choose a runner that still exists, such as `ubuntu-latest`, and look whether the job still works."),
    ("gha_long_run_script", "Move the script into a file and call that, so that it can be tested here."),
    ("gha_unknown_needs", "Correct the name of the job in `needs`, or add the job. GitHub refuses the workflow until then."),
    ("gha_needs_cycle", "Remove one `needs`. In a circle, no job can begin."),
    ("gha_missing_local_reference", "Correct the path in `uses`. It begins at the folder of the repository."),
    ("gl_unpinned_include", "Give the include a `ref:` with a tag or commit, or copy the file into the repository."),
    ("cci_unpinned_orb", "Give the orb a version that was published. `volatile` changes by itself."),
    ("ci_latest_image", "Give the image a fixed version, so that the pipeline does not change by itself."),
    ("ci_long_script", "Move the script into a file and call that, so that it can be tested here."),
    ("df_latest_tag", "Give the image a fixed version, or better its digest."),
    ("df_missing_user", "Make a user without rights in the last stage and change to it with `USER`. What it writes to must belong to it."),
    ("df_add_instead_of_copy", "Use `COPY` for files of the project. `ADD` also unpacks and downloads."),
    ("df_apt_no_cleanup", "Update, install and delete `/var/lib/apt/lists` in one `RUN`, so that the lists are in no layer."),
    ("df_secret_in_env", "Give the secret to the container when it starts, or mount it during the build. Replace one that was published."),
    ("df_cache_order", "Copy only the list of the dependencies, install them, and then copy the rest. So a change of the code does not install everything again."),
    ("compose_latest_image", "Give the image a fixed version."),
    ("compose_privileged", "Remove `privileged` and the network of the host. Allow only what the service needs."),
    ("compose_depends_cycle", "Break the circle. Let one service bear that the other starts later."),
    ("k8s_latest_tag", "Give the image a fixed version or its digest."),
    ("k8s_privileged", "Remove `privileged`, forbid more rights with `allowPrivilegeEscalation: false`, and do not run as root."),
    ("k8s_no_limits", "Add `requests` and `limits` for processor and memory, going by what it really uses."),
    ("k8s_no_probes", "Add a `readinessProbe`, and a `livenessProbe` when the program can hang."),
    ("ans_unnamed_task", "Add a `name` that says what is reached with the task."),
    ("ans_non_idempotent", "Use a module that does nothing the second time, or say with `creates`, `when` or `changed_when` when there is something to do."),
    ("sh_missing_strict_mode", "Write `set -euo pipefail` at the top, and say where something may fail."),
    ("sh_curl_pipe_sh", "Download a fixed version into a file, compare its checksum, and only then run it."),
    ("sh_unquoted_expansion", "Put the variable into quotes, so that a value with spaces stays one."),
    ("mk_missing_phony", "Add targets that are commands to `.PHONY`. Otherwise a file with that name stops them."),
    ("mk_duplicate_target", "Put the two together or rename one. Make takes only the last one."),
    ("repo_gitignore_gaps", "Add what is missing to `.gitignore`, and take files out of Git that are in it already."),
    ("repo_codeowners_stale", "Delete the line or correct its path, so that the right people are asked."),
];

/// `None` when it is about something else.
pub fn how_to_fix(kind: &str) -> Option<&'static str> {
    let advice = ADVICE.iter().find(|(one, _)| *one == kind);
    advice.map(|(_, advice)| *advice)
}

/// `tf_unused_local` is about Terraform, and the rest of its name is `unused_local`.
pub fn topic(kind: &str) -> Option<(&'static str, &str)> {
    let topics = TOPICS.iter();
    let mut topics = topics.filter_map(|(begin, topic)| Some((*topic, kind.strip_prefix(begin)?)));
    topics.next()
}

/// How people call it.
pub fn name(kind: InfraKind) -> &'static str {
    match kind {
        InfraKind::Terraform => "Terraform",
        InfraKind::Terragrunt => "Terragrunt",
        InfraKind::GithubActions => "GitHub Actions",
        InfraKind::GitlabCi => "GitLab CI",
        InfraKind::CircleCi => "CircleCI",
        InfraKind::AzurePipelines => "Azure Pipelines",
        InfraKind::Dockerfile => "Docker",
        InfraKind::Compose => "Compose",
        InfraKind::Kubernetes => "Kubernetes",
        InfraKind::Helm => "Helm",
        InfraKind::Ansible => "Ansible",
        InfraKind::CloudFormation => "CloudFormation",
        InfraKind::Shell => "Shell",
        InfraKind::Makefile => "Make",
        InfraKind::RepoConfig => "Repository",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use rusty_infra_analysis::registry;

    use super::*;

    #[test]
    fn there_is_advice_for_every_rule_and_no_other() {
        let rules: BTreeSet<_> = registry().iter().map(|rule| rule.id()).collect();
        let known: BTreeSet<_> = ADVICE.iter().map(|(kind, _)| *kind).collect();
        assert_eq!(rules, known);
    }
}
