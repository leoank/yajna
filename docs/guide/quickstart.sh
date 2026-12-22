#!/usr/bin/env bash
# The quickstart page as one script: its commands in order, with what the page tells you to
# write by hand written here. `checks.quickstart` runs it in an empty directory and holds the
# page's shell blocks to its lines; the page's sample outputs come from its log.
set -euo pipefail

# the ID in the path a command prints last; what it printed stays in the log
id() { tee /dev/stderr | tail -1 | grep -oE '(PRJ-[0-9]{4}|(EXP|RUN)-[0-9]{8}-[0-9a-z]{6})' | tail -1; }
set -v

# 1. Make a notebook
git init mylab && cd mylab
yajna init lab --author ada

# 2. Start a project
PRJ=$(yajna new project "Yeast heat shock" | id)

# 3. Ask a question
EXP=$(yajna new experiment "Does a 42C pulse slow growth?" --project $PRJ | id)
page=$(echo notes/projects/$PRJ-*/experiments/$EXP-*.md)
{
  sed -n '1,/^## Question/p' "$page" | sed '$d; s/^tags: .*/tags: [growth]/'
  cat <<'PAGE'
## Question
Does a 30-minute pulse at 42C slow growth in YPD?

## Hypothesis and predictions
It does: the doubling time rises above 2 h. If it does not, the pulse is too short.

## Plan
1. Grow with and without the pulse, and fit a doubling time to each.

## Success criteria
A doubling time for both, from three plates each.

PAGE
  sed -n '/^## Runs/,$p' "$page"
} > page.md && mv page.md "$page"

# 4. Keep a log
yajna log "Streaked plates for the heat shock work. #bench"

# 5. Commit
git add yajna.toml notes references .claude
git commit -m "notebook: first project"

# 6. Record a run
cat > grow.sh <<'RUN'
#!/usr/bin/env bash
# grow.sh
echo "fitting growth curve..."
echo '===RESULT=== {"doubling_h": 2.4, "temp_c": 42}'
RUN
chmod +x grow.sh
git add grow.sh && git commit -m "growth curve fit"
./grow.sh | yajna result --experiment $EXP --script grow.sh

# 7. Check it
yajna validate

# 8. Ask the notebook
yajna tree $PRJ
yajna runs $EXP --by doubling_h
yajna timeline $EXP
