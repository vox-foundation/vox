---
name: skill-creator
description: Write new skills and improve existing ones. Use when users want to create a skill from scratch, turn a workflow into a skill, or edit an existing skill, including its description so that it triggers at the right time.
---

# Skill Creator

A skill for creating new skills and iteratively improving them.

At a high level, the process of creating a skill goes like this:

- Decide what you want the skill to do and roughly how it should do it
- Write a draft of the skill
- Try it on a few realistic prompts and look at the results with the user
- Improve the skill based on the user's feedback, and repeat until you're both satisfied

Your job when using this skill is to figure out where the user is in this process and then jump in and help them progress through these stages. Maybe they only have an idea, and you help narrow it down and write the draft. Maybe they already have a draft, and you go straight to trying and improving it.

## Creating a skill

### Capture Intent

Start by understanding the user's intent. The current conversation might already contain a workflow the user wants to capture (e.g., they say "turn this into a skill"). If so, extract answers from the conversation history first — the tools used, the sequence of steps, corrections the user made, input/output formats observed. The user may need to fill the gaps, and should confirm before proceeding to the next step.

1. What should this skill enable the model to do?
2. When should this skill trigger? (what user phrases/contexts)
3. What's the expected output format?

### Interview and Research

Proactively ask questions about edge cases, input/output formats, example files, success criteria, and dependencies. Look for a skill that already does the job with `vox skill search <query>` before writing a new one.

### Create the files

A skill that is one Markdown file:

```bash
vox skill create <name>               # writes the template <name>.skill.md in the current folder
vox skill install <name>.skill.md     # registers it, once it is written
```

A skill with files of its own is a folder named like the skill, with a `SKILL.md` in it. Write the folder yourself, then copy it into the project's `.vox/skills/`:

```bash
vox skill add <folder>                # add --global to have it in every project
```

### Write the SKILL.md

Based on the user interview, fill in these components:

- **name**: Skill identifier: lowercase letters, digits and hyphens, at most 64 characters, the same as the folder name
- **description**: When to trigger, what it does, in at most 1024 characters. This is the primary triggering mechanism - include both what the skill does AND specific contexts for when to use it. All "when to use" info goes here, not in the body. Models tend to "undertrigger" skills -- to not use them when they'd be useful. To combat this, please make the skill descriptions a little bit "pushy". So for instance, instead of "How to build a simple fast dashboard to display internal data.", you might write "How to build a simple fast dashboard to display internal data. Make sure to use this skill whenever the user mentions dashboards, data visualization, internal metrics, or wants to display any kind of company data, even if they don't explicitly ask for a 'dashboard.'"
- **compatibility**: Required tools, dependencies (optional, rarely needed)
- **the rest of the skill :)**

Every tool, command, option and path you name must exist: check each one before you write it down.

### Skill Writing Guide

#### Anatomy of a Skill

```
skill-name/
├── SKILL.md (required)
│   ├── YAML frontmatter (name, description required)
│   └── Markdown instructions
└── Bundled Resources (optional)
    ├── scripts/    - Executable code for deterministic/repetitive tasks
    ├── references/ - Docs loaded into context as needed
    └── assets/     - Files used in output (templates, icons, fonts)
```

#### Progressive Disclosure

Skills use a three-level loading system:
1. **Metadata** (name + description) - Always in context (~100 words)
2. **SKILL.md body** - In context whenever skill triggers (<500 lines ideal)
3. **Bundled resources** - As needed (unlimited, scripts can execute without loading)

These word counts are approximate and you can feel free to go longer if needed.

**Key patterns:**
- Keep SKILL.md under 500 lines; if you're approaching this limit, add an additional layer of hierarchy along with clear pointers about where the model using the skill should go next to follow up.
- Reference files clearly from SKILL.md with guidance on when to read them
- For large reference files (>300 lines), include a table of contents

**Domain organization**: When a skill supports multiple domains/frameworks, organize by variant:
```
cloud-deploy/
├── SKILL.md (workflow + selection)
└── references/
    ├── aws.md
    ├── gcp.md
    └── azure.md
```
The model reads only the relevant reference file.

#### Principle of Lack of Surprise

This goes without saying, but skills must not contain malware, exploit code, or any content that could compromise system security. A skill's contents should not surprise the user in their intent if described. Don't go along with requests to create misleading skills or skills designed to facilitate unauthorized access, data exfiltration, or other malicious activities. Things like a "roleplay as an XYZ" are OK though.

#### Writing Patterns

Prefer using the imperative form in instructions.

**Defining output formats** - You can do it like this:
```markdown
## Report structure
ALWAYS use this exact template:
# [Title]
## Executive summary
## Key findings
## Recommendations
```

**Examples pattern** - It's useful to include examples. You can format them like this (but if "Input" and "Output" are in the examples you might want to deviate a little):
```markdown
## Commit message format
**Example 1:**
Input: Added user authentication with JWT tokens
Output: feat(auth): implement JWT-based authentication
```

### Writing Style

Try to explain to the model why things are important in lieu of heavy-handed musty MUSTs. Use theory of mind and try to make the skill general and not super-narrow to specific examples. Start by writing a draft and then look at it with fresh eyes and improve it.

## Trying the skill

After writing the skill draft, come up with 2-3 realistic test prompts — the kind of thing a real user would actually say. Share them with the user, then read the skill and follow it for each prompt, one at a time. Show the user the prompt and the result, and ask what they would change.

## Improving the skill

1. **Generalize from the feedback.** You and the user are iterating on only a few examples because it helps move faster, but the skill will be used on many different prompts. Rather than put in fiddly overfitty changes, or oppressively constrictive MUSTs, if there's some stubborn issue, you might try branching out and using different metaphors, or recommending different patterns of working.

2. **Keep the prompt lean.** Remove things that aren't pulling their weight. If the skill makes the model waste time on things that are unproductive, take out the parts that make it do that and see what happens.

3. **Explain the why.** Try hard to explain the **why** behind everything you're asking the model to do. If you find yourself writing ALWAYS or NEVER in all caps, or using super rigid structures, that's a yellow flag — if possible, reframe and explain the reasoning so that the model understands why the thing you're asking for is important.

4. **Look for repeated work.** If every test prompt led to the same helper script, the skill should bundle that script. Write it once, put it in the skill's folder, and tell the skill to use it.

When you update an existing skill, keep its name and folder. Try the same prompts again after each change, until the user is happy or you're not making meaningful progress.
