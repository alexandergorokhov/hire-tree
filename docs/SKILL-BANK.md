# Skill Bank: domain skills signed by licensed professionals

Hire Tree checks work before it is paid. The Skill Bank points the same idea
at domain knowledge. A licensed professional (a contador, an escribano)
writes down the rules they stand behind, each tied to its official source.
Any model may then answer from those rules, and only an answer that cites
them word for word passes.

The first skills are for software developers who are paid from
abroad (Wise, Payoneer, Deel, a foreign bank). Argentina goes first:

| Pack | What it answers | Status |
|---|---|---|
| [`ar-contador-exterior`](../skills/packs/ar-contador-exterior.json) | monotributo or responsable inscripto, invoicing foreign clients (Factura E), getting paid in dollars, Bienes Personales, the Inocencia Fiscal regime | draft until a matriculated contador signs it |
| [`ar-escribano-compra`](../skills/packs/ar-escribano-compra.json) | buying a first property with dollars earned abroad: origin of funds, documents, deed costs, the dossier to bring to the escribano | draft until an escribano signs it |
| [`mx-contador-extranjero`](../skills/drafts/mx-contador-extranjero.json) | Mexico: RESICO or actividad empresarial, IVA 0% on exported services, CFDI to foreign clients, monthly ISR | unpublished draft in `skills/drafts/` until a Mexican contador signs it |

A draft pack serves only an education-only brief with a notice saying so.

## Try it

```
make skills                       # validate every pack (published and drafts) and run its worked cases
cargo run -q -p hire-tree-skills --bin skillbank -- brief skills/packs ar-contador-exterior regime=monotributo channel=wise
make skills-web                   # copy the packs for the simulator, then open web/brief.html (make web)
```

As an MCP server (Claude, ChatGPT apps, any MCP client):

```
cargo build -q -p hire-tree-skills --bin skillbank
target/debug/skillbank mcp skills/packs
```

Tools: `list_skills`, `intake`, `brief`, `check_answer`, `check_job`, `book_consult`
(booking prints `not built yet` until the author connects a calendar).

## What a pack holds

One JSON file per skill, so the author can review it line by line:

- **intake**: the few questions asked first, each with fixed options. Rules
  and hand-offs match on these answers, never on free text.
- **rules**: a plain statement; `when` (which answers it applies to); the
  official source with a verbatim `quote` of 4 to 60 words; `as_of` (last
  checked); `review_by` (after this date the rule is withheld until someone
  checks it again); `volatile` for amounts and caps that move.
- **handoffs**: what only a person may do. `signed` marks work the law
  reserves to a licensed professional (a tax registration, a return, a deed);
  `consult` marks a conversation.
- **cases**: worked cases the author approves. For each profile, the rules
  the brief must include and must not include. `make skills` fails if any
  case fails, so a new version can't drop a rule silently.
- **author**, **status**, **offer**: who signs it (profession and
  licence), `draft` or `signed`, and the author's own booking link and
  price.

The validator refuses a pack whose sources are not https, whose quotes are
too short or too long, whose conditions name questions the intake never
asks, whose cases name rules that don't exist, or that says `signed`
without a licence and a date.

## The checks

- **Brief** (`engine::brief`): only rules whose conditions fit the
  person's answers, only fresh ones, each with its source and quote; the
  hand-offs that apply, signed work first; and which questions would unlock
  more. No model is involved, so the same answers always give the same
  brief.
- **Citation check** (`cite::check`): an answer written by any model
  passes only if every citation names a rule in the pack that applies to
  this person and is fresh, and quotes that rule's source word for word
  (after the same normalising as judge rubric 2's quote check). One bad
  citation fails the whole answer.

## Two tracks: verified jobs and subscriptions

Not every job can be judged. `job::JobSpec` says what is delivered and lists
1 to 7 checklist items, each with the check that decides it: `tests`,
`schema`, `citations`, `handoffs_shown`, `worked_cases` (machine checks),
`llm_rubric` (an AI judge that must quote evidence), `human_arbiter` (a
named expert), or `taste`.

- **Verified track**: every item has a check that can decide it, at least
  one is a machine or rubric check, and any human arbiter is named. Price
  is fixed up front and paid on pass; a fail pays nothing and goes on the
  record; an unclear result or a missing one goes to dispute.
- **Subscription track**: anything with a `taste` item, no checklist, or
  only a person to decide. Sold as monthly access to an author's skill,
  never paid per answer.

The first verified job type is `job::skill_answer_job`: an answer from a
pack, decided by three machine checks (every citation found in its rule's
source, every hand-off that applies shown, the pack passes its worked
cases). The MCP tool `check_job` runs it.

## Who earns what

- The person asking pays the professional directly, at the professional's
  price, for anything personal: a signed regime decision, a monthly
  service, a deed. The platform takes no share of professional fees.
- The professional pays the platform a software fee, per signed brief or as
  a monthly seat.
- Whoever authored a pack earns a royalty from those software fees when
  their pack was used. When the professional also wrote the pack, they get
  both.

This keeps the professional as the one who advises and signs, which
Argentina's Ley 20.488 requires for tax advice.

Not in this repository: the weighting behind royalties, probation for new
packs, and pay-on-pass settlement for skill answers.

## Writing a pack

1. Copy an existing pack, change `id`, `country`, `title`, `scope`.
2. Write the intake as a handful of fixed-option questions.
3. For each rule, open the official source, copy a short passage verbatim
   into `quote`, and set `as_of` to today and `review_by` to when it must be
   checked again (sooner for amounts and caps).
4. Add hand-offs for everything the law reserves to your profession.
5. Add at least five worked cases, then run `make skills`.
6. Set `status` to `signed`, with your licence and `signed_on`, only after
   you have checked every rule yourself.
