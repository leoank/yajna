-- Headless tests: nvim --headless -u NONE --cmd "set rtp^=tools/yajna.nvim" -l tools/yajna.nvim/tests/run.lua
-- Builds a scratch lab and a project repo next to it and checks resolution and parsing.

local yajna = require("yajna")
local failures = 0

local function check(cond, msg)
  if not cond then
    failures = failures + 1
    io.stderr:write("FAIL: " .. msg .. "\n")
  end
end

local function eq(a, b, msg)
  check(vim.deep_equal(a, b), ("%s: %s ~= %s"):format(msg, vim.inspect(a), vim.inspect(b)))
end

local function write(path, text)
  vim.fn.mkdir(vim.fs.dirname(path), "p")
  local f = assert(io.open(path, "w"))
  f:write(text)
  f:close()
end

local tmp = vim.fn.tempname()
vim.fn.mkdir(tmp, "p")
tmp = vim.uv.fs_realpath(tmp)
local lab = tmp .. "/notes-repo"
local prj = tmp .. "/toy"
write(lab .. "/yajna.toml", 'shape = "lab"\nnamespace = "yajna"\nvault = "notes"\n\n[repos]\ntoy = { url = "github:x/toy", path = "../toy" }\n')
write(lab .. "/notes/projects/PRJ-0001-archaeal/README.md", "---\nid: PRJ-0001\ntitle: Archaeal division\n---\n")
write(lab .. "/notes/projects/PRJ-0001-archaeal/experiments/EXP-0001-timing.md", "---\nid: EXP-0001\ntitle: \"Timing: a colon\"\n---\nSee [[PRO-0012@3|the protocol]] and [[toy/EXP-0001]] with [@shih2015cloning] and @nobody2020.\n")
write(lab .. "/notes/projects/PRJ-0001-archaeal/experiments/EXP-0001/notes.md", "sidecar, not a page\n")
write(lab .. "/notes/projects/PRJ-0001-archaeal/runs/RUN-20261016-k7f3.md", "---\nid: RUN-20261016-k7f3\n---\n")
write(lab .. "/notes/protocols/PRO-0012-transformation.md", "---\nid: PRO-0012\ntitle: Transformation\n---\n")
write(lab .. "/notes/references/shih2015cloning.md", "---\ncitekey: shih2015cloning\n---\n")
write(lab .. "/references/library.bib", "@book{other,\n  title = {x}\n}\n@article{nobody2020,\n  title = {y}\n}\n")
write(prj .. "/yajna.toml", 'shape = "project"\nnamespace = "toy"\n')
write(prj .. "/notes/README.md", "---\nid: PRJ-0001\ntitle: Toy\n---\n")
write(prj .. "/notes/experiments/EXP-0001-e.md", "---\nid: EXP-0001\ntitle: E\n---\n")

-- root and config
vim.cmd.edit(lab .. "/notes/protocols/PRO-0012-transformation.md")
eq(yajna.root(0), lab, "root from a page")
local cfg = yajna.config(lab)
eq(cfg.vault, lab .. "/notes", "vault")
eq(cfg.repos.toy.path, "../toy", "repos path")
eq(cfg.bibliography, lab .. "/references/library.bib", "default bibliography")
eq(yajna.config(prj).bibliography, prj .. "/notes/references/library.bib", "project bibliography")

-- resolution by filename
eq(yajna.resolve(lab, "PRO-0012"), lab .. "/notes/protocols/PRO-0012-transformation.md", "protocol")
eq(yajna.resolve(lab, "EXP-0001"), lab .. "/notes/projects/PRJ-0001-archaeal/experiments/EXP-0001-timing.md", "experiment, not its sidecar dir")
eq(yajna.resolve(lab, "PRJ-0001"), lab .. "/notes/projects/PRJ-0001-archaeal/README.md", "project README")
eq(yajna.resolve(lab, "RUN-20261016-k7f3"), lab .. "/notes/projects/PRJ-0001-archaeal/runs/RUN-20261016-k7f3.md", "run")
eq(yajna.resolve(lab, "PRO-0099"), nil, "missing")
eq(yajna.resolve(prj, "PRJ-0001"), prj .. "/notes/README.md", "project-shaped repo")
eq(yajna.resolve(prj, "EXP-0001"), prj .. "/notes/experiments/EXP-0001-e.md", "project-shaped experiment")
eq(yajna.resolve_ns(lab, "toy", "EXP-0001"), prj .. "/notes/experiments/EXP-0001-e.md", "namespaced")
local _, err = yajna.resolve_ns(lab, "nope", "EXP-0001")
check(err and err:match("no path"), "unknown namespace reports")

-- parsing
eq(yajna.id_prefix("EXP-0001-timing.md"), "EXP-0001", "curated id stops before the slug")
eq(yajna.id_prefix("RUN-20261016-k7f3.md"), "RUN-20261016-k7f3", "volume id keeps its suffix")
eq(yajna.id_prefix("notes.md"), nil, "no id")
eq(yajna.id_prefix("EXP-20261021-0k3m9x-timing.md"), "EXP-20261021-0k3m9x", "date id with the sortable suffix")
eq(yajna.id_prefix("ANA-20261021-0k3m9x.md"), "ANA-20261021-0k3m9x", "analysis date id")
-- every prefix the CLI dates (ADR-0022) and the volume ones with the 6-character suffix
for _, id in ipairs({ "PHS-20261106-2m7gv6", "DOC-20261106-2m7gv6", "AGS-20261128-qcn52y", "REV-20261124-gpd2r1", "LSN-20261222-q9x2ab", "RUN-20261128-qe2zgs", "ART-20261128-qe2zgs" }) do
  eq(yajna.id_prefix(id .. "-a-slug.md"), id, id .. " before its slug")
  eq(yajna.parse_target(id .. "|label"), { id = id }, id .. " as a link")
end
eq(yajna.parse_target("manthan/PHS-20261106-2m7gv6"), { ns = "manthan", id = "PHS-20261106-2m7gv6" }, "namespaced date id")
eq(yajna.parse_target("EXP-20261021-0k3m9x@2|x"), { id = "EXP-20261021-0k3m9x", version = "2" }, "date id link")
eq(yajna.parse_target("PRO-0012@3|the protocol"), { id = "PRO-0012", version = "3" }, "target with version and label")
eq(yajna.parse_target("toy/EXP-0001"), { ns = "toy", id = "EXP-0001" }, "namespaced target")
eq(yajna.parse_target("not a link"), nil, "prose in brackets")
local line = "See [[PRO-0012@3|the protocol]] and [[toy/EXP-0001]] with [@shih2015cloning] and @nobody2020, not PRO-0012@3 nor a@b.com."
eq(yajna.at_cursor(line, 4), { kind = "link", target = "PRO-0012@3|the protocol" }, "cursor on [[")
eq(yajna.at_cursor(line, 20), { kind = "link", target = "PRO-0012@3|the protocol" }, "cursor on label")
eq(yajna.at_cursor(line, 40), { kind = "link", target = "toy/EXP-0001" }, "second link")
eq(yajna.at_cursor(line, 60), { kind = "cite", key = "shih2015cloning" }, "bracketed citation")
eq(yajna.at_cursor(line, 80), { kind = "cite", key = "nobody2020" }, "bare citation")
eq(yajna.at_cursor(line, 33), nil, "between links")
eq(yajna.at_cursor(line, #line - 3), nil, "email is not a citation")

-- follow from a real buffer
vim.cmd.edit(lab .. "/notes/projects/PRJ-0001-archaeal/experiments/EXP-0001-timing.md")
vim.api.nvim_win_set_cursor(0, { 5, 6 })
check(yajna.follow(), "follow returns true on a link")
eq(vim.api.nvim_buf_get_name(0), lab .. "/notes/protocols/PRO-0012-transformation.md", "followed to the protocol")
vim.cmd.edit(lab .. "/notes/projects/PRJ-0001-archaeal/experiments/EXP-0001-timing.md")
vim.api.nvim_win_set_cursor(0, { 5, 40 })
yajna.follow()
eq(vim.api.nvim_buf_get_name(0), prj .. "/notes/experiments/EXP-0001-e.md", "followed across repos")
vim.cmd.edit(lab .. "/notes/projects/PRJ-0001-archaeal/experiments/EXP-0001-timing.md")
vim.api.nvim_win_set_cursor(0, { 5, 60 })
yajna.follow()
eq(vim.api.nvim_buf_get_name(0), lab .. "/notes/references/shih2015cloning.md", "citation with a note")
vim.cmd.edit(lab .. "/notes/projects/PRJ-0001-archaeal/experiments/EXP-0001-timing.md")
vim.api.nvim_win_set_cursor(0, { 5, 80 })
yajna.follow()
eq(vim.api.nvim_buf_get_name(0), lab .. "/references/library.bib", "citation without a note opens the bib")
eq(vim.api.nvim_win_get_cursor(0)[1], 4, "at its entry")
vim.cmd.edit(lab .. "/notes/projects/PRJ-0001-archaeal/experiments/EXP-0001-timing.md")
vim.api.nvim_win_set_cursor(0, { 1, 0 })
check(not yajna.follow(), "nothing under the cursor")

-- citations: the page's own bibliographies, the entry under the cursor, completion
local pdir = lab .. "/notes/projects/PRJ-0001-archaeal"
write(pdir .. "/proposal.bib", '@comment{x}\n@Article{gao2024ring,\n  author = {Gao, Wei and Lee, Ana and Roy, B. and Chu, D.},\n  title = {The {ESCRT} ring\n           in archaea},\n  journal = "Nature",\n  year = 2024,\n  doi = {10.1/ring},\n}\n')
write(pdir .. "/proposal.md", "---\ntitle: Proposal\nbibliography:\n  - proposal.bib\n  - 'missing.bib'\nstatus: draft\n---\nAs [@gao2024ring] and @nobody2020 showed, @ga\n")
vim.cmd.edit(pdir .. "/proposal.md")
eq(yajna.own_bibliographies(0), { pdir .. "/proposal.bib", pdir .. "/missing.bib" }, "own bibliographies, a YAML list")
eq(yajna.bibliographies(lab, 0)[1], lab .. "/references/library.bib", "the notebook's first")
local entries = yajna.bib_entries(pdir .. "/proposal.bib")
eq(#entries, 1, "@comment is not an entry")
eq({ entries[1].key, entries[1].type, entries[1].line }, { "gao2024ring", "article", 2 }, "key, type, line")
eq(entries[1].fields.title, "The ESCRT ring in archaea", "braces and line breaks folded")
eq({ entries[1].fields.journal, entries[1].fields.year, entries[1].fields.doi }, { "Nature", "2024", "10.1/ring" }, "quoted, bare, braced")
local d = yajna.describe(lab, "gao2024ring", 0)
eq(d[2], "Gao, Wei et al. (2024)", "authors shortened past three")
eq({ d[3], d[4], d[5] }, { "The ESCRT ring in archaea", "Nature", "doi:10.1/ring" }, "title, venue, DOI")
eq(yajna.describe(lab, "nobody2020", 0)[2], "y", "an entry with a title only")
check(yajna.describe(lab, "nowhere", 0)[1]:match("not in"), "a key in no bibliography says so")
vim.api.nvim_win_set_cursor(0, { 8, 8 })
check(yajna.hover(), "K on a citation")
vim.api.nvim_win_set_cursor(0, { 8, 0 })
check(not yajna.hover(), "K elsewhere is not ours")
vim.api.nvim_win_set_cursor(0, { 8, 8 })
yajna.follow()
eq({ vim.api.nvim_buf_get_name(0), vim.api.nvim_win_get_cursor(0)[1] }, { pdir .. "/proposal.bib", 2 }, "followed into the page's own bib")
vim.cmd.edit(pdir .. "/proposal.md")
-- in normal mode the cursor stays on the last character, the g of @ga
vim.api.nvim_win_set_cursor(0, { 8, 44 })
eq(yajna.complete(1, ""), 43, "completion starts after the @")
eq(vim.tbl_map(function(i) return i.word end, yajna.complete(0, "ga")), { "gao2024ring" }, "keys from the page's own bib")
eq(#yajna.complete(0, ""), 3, "and the notebook's")
eq(yajna.complete(0, "GAO")[1].info, "The ESCRT ring in archaea", "with the title")
vim.api.nvim_win_set_cursor(0, { 8, 2 })
eq(yajna.complete(1, ""), -3, "not after an @")
yajna.attach(0)
eq(vim.bo.completefunc, "v:lua.require'yajna'.complete", "completefunc set when free")
local inline = lab .. "/notes/projects/PRJ-0001-archaeal/inline.md"
write(inline, '---\nbibliography: [proposal.bib, "/abs/other.bib"]\n---\n')
vim.cmd.edit(inline)
eq(yajna.own_bibliographies(0), { pdir .. "/proposal.bib", "/abs/other.bib" }, "an inline list, an absolute path")
write(inline, "---\nbibliography: proposal.bib\n---\n")
vim.cmd("edit!")
eq(yajna.own_bibliographies(0), { pdir .. "/proposal.bib" }, "one path")

-- entities and backlinks
local ids = vim.tbl_map(function(e) return e.id end, yajna.entities(lab))
eq(ids, { "EXP-0001", "PRJ-0001", "PRO-0012", "RUN-20261016-k7f3" }, "entities by filename, sidecars skipped")
eq(yajna.entities(lab)[1].title, "Timing: a colon", "quoted title unquoted")
eq(yajna.entities(prj)[2].id, "PRJ-0001", "project-shaped README is the project")
vim.cmd.edit(lab .. "/notes/protocols/PRO-0012-transformation.md")
eq(yajna.current_id(), "PRO-0012", "current id")
yajna.backlinks()
local qf = vim.fn.getqflist()
eq(#qf, 1, "one backlink")
check(qf[1] and vim.fs.basename(vim.fn.bufname(qf[1].bufnr)) == "EXP-0001-timing.md", "backlink from the experiment")

-- a link from another notebook's side, its namespace with a `-`, and a run by what it asks
write(lab .. "/notes/projects/PRJ-0001-archaeal/far.md", "See [[my-lab/PRO-0012@2|the protocol]].\n")
vim.cmd.edit(lab .. "/notes/protocols/PRO-0012-transformation.md")
yajna.backlinks()
eq(#vim.fn.getqflist(), 2, "a backlink through a namespace with a -")
local asked = lab .. "/notes/projects/PRJ-0001-archaeal/runs/RUN-20261017-b2c4.md"
write(asked, "---\nid: RUN-20261017-b2c4\ntype: run\nasks: does a longer pulse help?   # what was tried\nfound: null\n---\n")
local run = vim.tbl_filter(function(e) return e.id == "RUN-20261017-b2c4" end, yajna.entities(lab))[1]
eq(run and run.title, "does a longer pulse help?", "a run is found by what it asks")
write(asked, "---\nid: RUN-20261017-b2c4\ntype: run\nasks: \"is step #3 of #12 slow?\"   # what was tried\n---\n")
run = vim.tbl_filter(function(e) return e.id == "RUN-20261017-b2c4" end, yajna.entities(lab))[1]
eq(run and run.title, "is step #3 of #12 slow?", "a # in a quoted value is part of it")
vim.fn.delete(asked)

-- reviews (needs git and yajna)
local here = vim.fs.dirname(debug.getinfo(1, "S").source:sub(2))
dofile(here .. "/review.lua")({ check = check, eq = eq, write = write, tmp = tmp })

if failures > 0 then
  io.stderr:write(failures .. " failure(s)\n")
  os.exit(1)
end
print("yajna.nvim: all checks passed")
