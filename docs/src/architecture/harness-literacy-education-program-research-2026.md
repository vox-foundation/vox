---
title: "Harness Literacy Education Program: Feasibility & Solo-Capacity Research (2026)"
description: "Feasibility of a narrowly scoped, tool-agnostic teen education program on supervising AI coding agents as a fiscally sponsored charitable project, after HCB declined Vox Foundation as too broad in scope."
category: "Architecture SSOTs"
status: "research"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-generated"
authorship_model: "claude-opus"
training_eligible: false
---

# Harness Literacy Education Program: Feasibility & Solo-Capacity Research (2026)

<!-- kb:summary -->
HCB (Hack Club's fiscal sponsorship program) declined Vox Foundation in November 2026 because the project's scope was too large. They pointed to IRS skepticism that open-source software development is charitable on its own. This report evaluates a narrower follow-up: sponsoring only a free, tool-agnostic education program that teaches teenagers to supervise, check, and understand code written by AI coding agents. It covers fit with Hack Club's mission, legal and model-access risks, and a capacity plan for one developer who is also maintaining Vox and Vox Axis. HCB would be used only to receive donations, not to request funding.
<!-- /kb:summary -->

> **Companion to:** [vox-foundation-fiscal-sponsorship-research-2026.md](vox-foundation-fiscal-sponsorship-research-2026.md). Evidence gathered 2026-12-05. Not legal or tax advice.

---

## 1. Context: what HCB actually said

- Vox Foundation applied to HCB on 2026-11-20. After an intro call on 2026-11-24, the account manager wrote that **"the scope of the project is too large for HCB to accommodate at this time,"** and offered to revisit later.
- On the call they referred to Mill Law Center's [*More 501(c)(3) Rejections: Open Source Software Edition*](https://www.mill.law/blog/more-501c3-rejections-open-source-software-edition). The point of that article: the IRS does not treat general-purpose open-source development as inherently charitable, because permissively licensed code serves commercial users equally. Exemption depends on activities that clearly fit "educational," "charitable," or "scientific."
- They suggested leaning into **education**.

**Reading:** the problem is not the idea of Vox. It is that "a foundation for a programming language, IDE, and ML stack" is too broad and not clearly charitable. A small project with a single educational purpose answers both concerns.

## 2. Proposed reframe

Sponsor **only the education program**, not Vox Foundation as a whole.

| | Before (declined) | After (proposed) |
| :-- | :-- | :-- |
| Sponsored project | Vox Foundation (language, compiler, Axis, MENS) | One education program |
| Purpose | Open-source development | Teaching teens to check and understand AI-written code |
| Money in | General donations to Vox | Donations restricted to the program |
| Money out | Development, infrastructure | Course hosting, model credits, prizes, optional teen co-author stipends |
| Vox / Axis role | The project itself | One optional tool among several |

Vox development keeps being funded outside HCB (GitHub Sponsors, direct grants), as the companion report recommends. That keeps the Model A asset lock and the IRC § 4958 related-party concerns away from Vox IP and from NextGen Interactive LLC.

## 3. Mission fit (tailwinds)

1. **It supports a rule Hack Club already enforces.** Their You Ship, We Ship (YSWS) grant programs ban "vibe coding." They require AI-use declarations, time tracking (Hackatime), and natural commit histories, and reviewers reject submissions the builder can't explain. A course that teaches teens to read changes, write tests first, notice when an agent cheats, and explain their own code lightens that review load.
2. **Model access is already solved by Hack Club.** ai.hackclub.com is a free, OpenAI-compatible, OpenRouter-backed API for teens. Vox already routes through OpenRouter and Ollama (`crates/vox-actor-runtime/src/model_resolution.rs`). *Unverified:* that Axis accepts a custom base URL end to end.
3. **The research supports this approach.** 2025–26 studies on novices using AI coding tools report overconfidence and over-reliance. The interventions that help are predicting before running, explaining before viewing, and assessing code review instead of syntax. That is what this program teaches.
4. **Workshops are open contributions.** Hack Club Workshops are README-based and accepted by pull request, so the program can reach clubs without HCB doing any extra work.

## 4. Risks

| Risk | Severity | Mitigation |
| :-- | :-- | :-- |
| Reads as "learn to vibe-code" | High | Plain framing: *check, understand, own*. Capstone meets YSWS rules (AI declaration, explain your own code, write your own README). |
| Private benefit: looks like Vox Axis marketing | High | Tool-agnostic by design. Axis is optional, with no promotional placement. CC-BY-4.0 content. |
| Teen-led intake policy (June 2026 Help Center) | Medium–High | Invite Hack Club teens as co-authors or reviewers. HCB already engaged with an adult applicant, so the policy is not absolute. |
| Model ToS for minors (Gemini API is 18+ and bars services likely used by under-18s; Anthropic consumer products are 18+) | High | Only ai.hackclub.com or local Ollama. Never hand a Vox-owned key to a minor. |
| Axis is pre-1.0 desktop software; many teens use Chromebooks | Medium | Core sessions need only a browser and a terminal. |
| Adult working with minors | Medium | Follow Hack Club's code of conduct. Public channels only, no 1:1 DMs. |
| **Solo-maintainer overload** | **High** | See §5. |

## 5. Solo-capacity plan

One person is maintaining Vox, Vox Axis, and now a course. The plan only works if the course **feeds off work already being done** and has **hard limits**.

### 5.1 Principles

- **Reuse, don't create.** Teaching material comes from artifacts Vox already produces: real agent transcripts, `AGENTS.md` and `.agents/rules/00-core.md` (a working list of agent failure modes), and real reverted agent diffs, which become the "spot the cheat" exercise bank. Writing the course partly doubles as documenting Vox's own agent discipline.
- **Async first.** Sessions are self-guided READMEs that club leaders run. No recurring live teaching commitment.
- **Tool-agnostic means less upkeep.** Because the course doesn't depend on Axis features, Axis changes don't break it. Axis-specific labs wait until Axis reaches 1.0.
- **Money only follows donations.** Nothing is promised that needs funds the program doesn't have. Teen stipends and prizes only happen if donations arrive.

### 5.2 Time budget

| Phase | Duration | Weekly hours | Output |
| :-- | :-- | :-- | :-- |
| Draft | 4 weeks | ~4 | Sessions 1–3 |
| Draft | 4 weeks | ~4 | Sessions 4–6, exercise bank |
| Pilot | 6 weeks | ~2 | One or two clubs run it; Slack Q&A only |
| Revise + publish | 2 weeks | ~4 | Workshops PR, short public report |
| Steady state | ongoing | ~1 | Issues, PR review, yearly refresh |

About **50–60 hours total** in the first four months. That should be less than 15% of a full-time week.

### 5.3 Administrative overhead of fiscal sponsorship

- HCB takes 7% of incoming revenue. Card receipts are due within 7 days or the card locks. Reimbursements need itemized receipts.
- **Minimise it:** few, predictable expenses (one model-credit top-up, one prize order). Use reimbursements, not cards, where possible. Batch admin into one monthly session.
- If donations stay below roughly \$500/yr, sponsorship overhead may not be worth it. A public "donate model credits / hardware directly" page could replace it.

### 5.4 Stop rules

- If the program takes more than ~6 hrs/week for three weeks running, pause new content.
- If fewer than two clubs sign up for the pilot, publish the workshops as an open contribution and drop the sponsorship track.
- Vox correctness and security work always comes first.

## 6. Likelihood

| Outcome | Estimate | Basis |
| :-- | :-- | :-- |
| HCB willing to talk again | High | They explicitly offered to revisit and suggested education. |
| HCB accepts the narrowed education project | Moderate | Fixes the scope and charitable-purpose objections; the teen-led policy remains a question. |
| Workshops accepted by Hack Club as an open contribution | Moderate–High | Fits the mission; accepted by PR. |
| Solo developer sustains it alongside Vox | Moderate | Only with §5 limits; low if it becomes a live-teaching commitment. |

## 7. Next step

Send a short reply in the existing HCB thread proposing the narrowed scope, and ask whether it would fit **or** whether they'd prefer to see it run first as a standalone contribution. The draft lives in Gmail drafts, not in this repo.
