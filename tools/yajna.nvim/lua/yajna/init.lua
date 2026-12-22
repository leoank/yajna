-- yajna.nvim: follow [[ID]] links and @citekey citations in a yajna vault, show and
-- complete citations, jump to a page by ID or title, list backlinks. Pure Lua; needs no yajna binary. Resolution is
-- by filename, which the conventions fix: EXP-0001-slug.md, RUN-20261016-k7f3.md,
-- projects/PRJ-0001-slug/README.md, and notes/README.md in a project-shaped repo.

local M = {}

--- The page ID at the start of s: `PRJ-0001` (counted) or `RUN-20261016-k7f3` (volume).
local function id_prefix(s)
  -- a date ID (`EXP-20261021-0k3m9x`, or the older 4-character suffix) before a counter ID,
  -- so the date is never read as a number
  for _, n in ipairs({ 6, 4 }) do
    local m = s:match("^(%u%u%u%-%d%d%d%d%d%d%d%d%-" .. ("[%da-z]"):rep(n) .. ")")
    if m and not s:sub(#m + 1, #m + 1):match("[%da-z]") then
      return m
    end
  end
  return s:match("^(%u%u%u%-%d%d%d%d%d*)")
end
M.id_prefix = id_prefix

local function read_lines(path, n)
  local f = io.open(path, "r")
  if not f then
    return nil
  end
  local lines = {}
  for line in f:lines() do
    lines[#lines + 1] = line
    if n and #lines >= n then
      break
    end
  end
  f:close()
  return lines
end

--- Repo root for a buffer: the nearest directory upwards holding yajna.toml.
function M.root(buf)
  local name = vim.api.nvim_buf_get_name(buf or 0)
  local dir = name ~= "" and vim.fs.dirname(name) or vim.fn.getcwd()
  local found = vim.fs.find("yajna.toml", { upward = true, path = dir, type = "file" })[1]
  return found and vim.fs.dirname(found) or nil
end

--- The parts of yajna.toml the plugin needs: vault, shape, bibliography, author, [repos] paths.
function M.config(root)
  local cfg = { vault = "notes", shape = "lab", bibliography = nil, repos = {} }
  local lines = read_lines(root .. "/yajna.toml") or {}
  local section = nil
  for _, raw in ipairs(lines) do
    local line = raw:gsub("#.*$", ""):gsub("^%s+", ""):gsub("%s+$", "")
    local sec = line:match("^%[([%w_%-]+)%]$")
    if sec then
      section = sec
    elseif section == nil then
      local k, v = line:match('^([%w_]+)%s*=%s*"(.-)"$')
      if k == "vault" or k == "shape" or k == "bibliography" or k == "author" then
        cfg[k] = v
      end
    elseif section == "repos" then
      local ns, rest = line:match("^([%w_%-]+)%s*=%s*(.+)$")
      if ns then
        cfg.repos[ns] = { path = rest:match('path%s*=%s*"(.-)"') }
      end
    end
  end
  cfg.vault = root .. "/" .. cfg.vault
  if not cfg.bibliography then
    cfg.bibliography = cfg.shape == "project" and "notes/references/library.bib" or "references/library.bib"
  end
  cfg.bibliography = root .. "/" .. cfg.bibliography
  return cfg
end

--- Path of the page for an ID in the repo at root, or nil.
function M.resolve(root, id)
  local cfg = M.config(root)
  if cfg.shape == "project" and id:match("^PRJ%-") then
    local readme = cfg.vault .. "/README.md"
    return vim.uv.fs_stat(readme) and readme or nil
  end
  local hits = vim.fn.globpath(cfg.vault, "**/" .. id .. "*", false, true)
  table.sort(hits)
  for _, hit in ipairs(hits) do
    local base = vim.fs.basename(hit)
    if base == id .. ".md" or base:match("^" .. vim.pesc(id) .. "%-.*%.md$") then
      return hit
    end
  end
  for _, hit in ipairs(hits) do
    local base = vim.fs.basename(hit)
    if base:match("^" .. vim.pesc(id) .. "%-") and vim.uv.fs_stat(hit .. "/README.md") then
      return hit .. "/README.md"
    end
  end
  return nil
end

--- Resolve `ns/ID` through [repos] when that repo's path is on disk.
function M.resolve_ns(root, ns, id)
  local repo = M.config(root).repos[ns]
  if not repo or not repo.path then
    return nil, ("namespace %s has no path in [repos]"):format(ns)
  end
  local other = vim.fs.normalize(root .. "/" .. repo.path)
  if not vim.uv.fs_stat(other .. "/yajna.toml") then
    return nil, ("%s is not checked out at %s"):format(ns, other)
  end
  return M.resolve(other, id), nil
end

--- Parse a link target: "ns/ID@3|label" -> { ns = "ns", id = "ID", version = "3" }.
function M.parse_target(target)
  target = target:gsub("|.*$", ""):gsub("^%s+", ""):gsub("%s+$", "")
  local ns, rest = target:match("^([%l][%w_%-]*)/(.+)$")
  rest = rest or target
  local id = id_prefix(rest)
  if not id then
    return nil
  end
  local tail = rest:sub(#id + 1)
  local version = tail:match("^@(%d+)$")
  if tail ~= "" and not version then
    return nil
  end
  return { ns = ns, id = id, version = version }
end

--- The [[link]] or @citation under the cursor on `line` at byte column `col` (0-based).
function M.at_cursor(line, col)
  local pos = 1
  while true do
    local s, e, inner = line:find("%[%[([^%]]-)%]%]", pos)
    if not s then
      break
    end
    if col + 1 >= s and col + 1 <= e then
      return { kind = "link", target = inner }
    end
    pos = e + 1
  end
  pos = 1
  while true do
    local s, e, key = line:find("@([%a][%w:_%-]*)", pos)
    if not s then
      break
    end
    -- trim trailing punctuation that is not part of a key
    while key:match("[:_%-]$") do
      key = key:sub(1, -2)
      e = e - 1
    end
    local before = s > 1 and line:sub(s - 1, s - 1) or ""
    if col + 1 >= s - 1 and col + 1 <= e and not before:match("[%w/.]") then
      return { kind = "cite", key = key }
    end
    pos = e + 1
  end
  return nil
end

local function open(path, lnum)
  vim.cmd.edit(vim.fn.fnameescape(path))
  if lnum then
    vim.api.nvim_win_set_cursor(0, { lnum, 0 })
  end
end

--- A page's own bibliographies: its `bibliography` field, a path or a list of paths
--- relative to the page, as pandoc takes it (and yajna validate).
function M.own_bibliographies(buf)
  buf = buf or 0
  local path = vim.api.nvim_buf_get_name(buf)
  local lines = vim.api.nvim_buf_get_lines(buf, 0, 200, false)
  if lines[1] ~= "---" then
    return {}
  end
  local found, list = {}, false
  for i = 2, #lines do
    local line = lines[i]
    if line == "---" or line == "..." then
      break
    end
    local unquote = function(v)
      return (v:gsub("^%s+", ""):gsub("%s+$", ""):gsub('^"(.*)"$', "%1"):gsub("^'(.*)'$", "%1"))
    end
    local v = line:match("^bibliography:%s*(.-)%s*$")
    if v then
      list = v == ""
      if v:match("^%[.*%]$") then
        for item in v:sub(2, -2):gmatch("[^,]+") do
          found[#found + 1] = unquote(item)
        end
      elseif v ~= "" then
        found[#found + 1] = unquote(v)
      end
    elseif list and line:match("^%s+%-%s") then
      found[#found + 1] = unquote(line:match("^%s+%-%s(.*)$"))
    elseif not line:match("^%s") then
      list = false
    end
  end
  local dir = path ~= "" and vim.fs.dirname(path) or vim.fn.getcwd()
  local out = {}
  for _, f in ipairs(found) do
    if f ~= "" then
      out[#out + 1] = vim.fs.normalize(f:sub(1, 1) == "/" and f or (dir .. "/" .. f))
    end
  end
  return out
end

--- Every .bib a buffer's citations resolve in: the notebook's, then the page's own.
function M.bibliographies(root, buf)
  local out = { M.config(root).bibliography }
  vim.list_extend(out, M.own_bibliographies(buf))
  return out
end

--- The value of a bibtex field: `{...}` (braces balanced), `"..."` or a bare word.
local function field_value(text, at)
  local c = text:sub(at, at)
  if c == "{" then
    local depth, i = 0, at
    while i <= #text do
      local ch = text:sub(i, i)
      if ch == "{" then
        depth = depth + 1
      elseif ch == "}" then
        depth = depth - 1
        if depth == 0 then
          return text:sub(at + 1, i - 1)
        end
      end
      i = i + 1
    end
    return text:sub(at + 1)
  elseif c == '"' then
    return text:match('^"(.-)"', at)
  end
  return text:match("^([%w%-_.:/]+)", at)
end

--- The entries of a .bib file as { key, type, line, path, fields = { title, author, ... } },
--- in file order; empty when it cannot be read.
function M.bib_entries(path)
  local lines = read_lines(path)
  if not lines then
    return {}
  end
  local out = {}
  for i, line in ipairs(lines) do
    local typ, key = line:match("^%s*@(%w+)%s*{%s*([^,%s]+)%s*,")
    if typ and not ({ comment = true, string = true, preamble = true })[typ:lower()] then
      -- the entry's text runs to the next entry's start
      local j = i + 1
      while j <= #lines and not lines[j]:match("^%s*@%w+%s*{") do
        j = j + 1
      end
      local text = table.concat(lines, "\n", i, j - 1)
      local fields = {}
      local pos = text:find(",") or #text
      while true do
        local s, e, name = text:find("([%a_%-]+)%s*=%s*", pos)
        if not s then
          break
        end
        local v = field_value(text, e + 1) or ""
        fields[name:lower()] = (v:gsub("[{}]", ""):gsub("%s+", " "))
        pos = e + #v + 1
      end
      out[#out + 1] = { key = key, type = typ:lower(), line = i, path = path, fields = fields }
    end
  end
  return out
end

--- The entry for a key in the buffer's bibliographies, the first that has it.
function M.find_entry(root, key, buf)
  for _, bib in ipairs(M.bibliographies(root, buf)) do
    for _, e in ipairs(M.bib_entries(bib)) do
      if e.key == key then
        return e
      end
    end
  end
  return nil
end

--- Open the reading note for a citekey, or the entry in a bibliography.
function M.open_citation(root, key)
  local cfg = M.config(root)
  local note = cfg.vault .. "/references/" .. key .. ".md"
  if vim.uv.fs_stat(note) then
    return open(note)
  end
  local e = M.find_entry(root, key, 0)
  if e then
    return open(e.path, e.line)
  end
  vim.notify(("yajna: @%s has no note and is not in a bibliography"):format(key), vim.log.levels.WARN)
end

--- What a reference is, as lines: authors, year, title, venue, DOI or URL, where it is.
function M.describe(root, key, buf)
  local e = M.find_entry(root, key, buf)
  if not e then
    return { "@" .. key .. ": not in " .. table.concat(vim.tbl_map(function(b)
      return vim.fn.fnamemodify(b, ":~:.")
    end, M.bibliographies(root, buf)), ", ") }
  end
  local f = e.fields
  local out = { "@" .. key .. "  (" .. e.type .. ")" }
  local who = f.author or f.editor
  if who then
    local names = vim.split(who, "%s+and%s+")
    who = #names > 3 and (names[1] .. " et al.") or table.concat(names, "; ")
  end
  local add = function(v)
    if v and v ~= "" then
      out[#out + 1] = v
    end
  end
  add(table.concat(vim.tbl_filter(function(x)
    return x ~= nil and x ~= ""
  end, { who, f.year and ("(" .. f.year .. ")") }), " "))
  add(f.title)
  add(f.journal or f.booktitle or f.publisher)
  add(f.doi and ("doi:" .. f.doi) or f.url)
  local note = M.config(root).vault .. "/references/" .. key .. ".md"
  add(vim.uv.fs_stat(note) and ("note: " .. vim.fn.fnamemodify(note, ":~:.")) or nil)
  add(vim.fn.fnamemodify(e.path, ":~:.") .. ":" .. e.line)
  return out
end

--- Show the reference under the cursor in a float. Returns true when there was one.
function M.hover()
  local root = M.root(0)
  if not root then
    return false
  end
  local hit = M.at_cursor(vim.api.nvim_get_current_line(), vim.api.nvim_win_get_cursor(0)[2])
  if not hit or hit.kind ~= "cite" then
    return false
  end
  vim.lsp.util.open_floating_preview(M.describe(root, hit.key, 0), "", { border = "rounded", focus_id = "yajna_cite" })
  return true
end

--- `completefunc` for citation keys after `@`: each key of the buffer's bibliographies,
--- with its year and title.
function M.complete(findstart, base)
  if findstart == 1 then
    local line = vim.api.nvim_get_current_line():sub(1, vim.api.nvim_win_get_cursor(0)[2])
    local s = line:find("@[%w:_%-]*$")
    if not s or (s > 1 and line:sub(s - 1, s - 1):match("[%w/.]")) then
      return -3
    end
    return s -- the column after the @, 0-based
  end
  local root = M.root(0)
  if not root then
    return {}
  end
  local items, seen = {}, {}
  for _, bib in ipairs(M.bibliographies(root, 0)) do
    for _, e in ipairs(M.bib_entries(bib)) do
      if not seen[e.key] and vim.startswith(e.key:lower(), base:lower()) then
        seen[e.key] = true
        items[#items + 1] = { word = e.key, menu = e.fields.year, info = e.fields.title, dup = 0 }
      end
    end
  end
  return items
end

--- Follow whatever is under the cursor. Returns true when something was followed.
function M.follow()
  local root = M.root(0)
  if not root then
    return false
  end
  local line = vim.api.nvim_get_current_line()
  local col = vim.api.nvim_win_get_cursor(0)[2]
  local hit = M.at_cursor(line, col)
  if not hit then
    return false
  end
  if hit.kind == "cite" then
    M.open_citation(root, hit.key)
    return true
  end
  local t = M.parse_target(hit.target)
  if not t then
    vim.notify("yajna: not a link to a page: [[" .. hit.target .. "]]", vim.log.levels.WARN)
    return true
  end
  local path, err
  if t.ns then
    path, err = M.resolve_ns(root, t.ns, t.id)
  else
    path = M.resolve(root, t.id)
  end
  if not path then
    vim.notify("yajna: " .. (err or ("no page for " .. t.id)), vim.log.levels.WARN)
    return true
  end
  open(path)
  return true
end

--- Every page in the vault as { id, title, path }, sorted by ID; a run's title is what it asks.
function M.entities(root)
  local cfg = M.config(root)
  local out = {}
  for _, path in ipairs(vim.fn.globpath(cfg.vault, "**/*.md", false, true)) do
    local base = vim.fs.basename(path)
    local id = id_prefix(base)
    if base == "README.md" then
      id = id_prefix(vim.fs.basename(vim.fs.dirname(path)))
      if not id and cfg.shape == "project" and path == cfg.vault .. "/README.md" then
        id = "PRJ-0001"
      end
    end
    if id then
      -- a run has no title: what it asks says which it is
      local title, asks = "", ""
      for _, line in ipairs(read_lines(path, 20) or {}) do
        local key, value = line:match("^(%l+):%s*(.-)%s*$")
        -- quoted, up to its closing quote; plain, up to a comment
        value = value and (value:match('^"(.*)"') or value:match("^'(.*)'") or value:gsub("%s+#.*$", ""))
        if key == "title" then
          title = value
        elseif key == "asks" and value ~= "null" then
          asks = value
        end
      end
      title = title ~= "" and title or asks
      out[#out + 1] = { id = id, title = title, path = path }
    end
  end
  table.sort(out, function(a, b)
    return a.id < b.id
  end)
  return out
end

--- Pick a page by ID or title and open it.
function M.find()
  local root = M.root(0)
  if not root then
    return vim.notify("yajna: not inside a yajna repo", vim.log.levels.WARN)
  end
  local items = M.entities(root)
  vim.ui.select(items, {
    prompt = "yajna page",
    format_item = function(e)
      return e.title ~= "" and (e.id .. "  " .. e.title) or e.id
    end,
  }, function(choice)
    if choice then
      open(choice.path)
    end
  end)
end

--- The ID of the page in the current buffer, from its filename.
function M.current_id()
  local root = M.root(0)
  if not root then
    return nil
  end
  local path = vim.api.nvim_buf_get_name(0)
  local base = vim.fs.basename(path)
  if base == "README.md" then
    local cfg = M.config(root)
    if cfg.shape == "project" and path == cfg.vault .. "/README.md" then
      return "PRJ-0001"
    end
    return id_prefix(vim.fs.basename(vim.fs.dirname(path)))
  end
  return id_prefix(base)
end

--- Every line in the vault that links to the current page, in the quickfix list.
function M.backlinks()
  local root = M.root(0)
  local id = M.current_id()
  if not root or not id then
    return vim.notify("yajna: the current buffer is not a page", vim.log.levels.WARN)
  end
  local cfg = M.config(root)
  local pattern = "\\[\\[\\%([a-z][a-z0-9_-]*\\/\\)\\=" .. id .. "\\%(@\\d\\+\\)\\=\\%(|[^\\]]*\\)\\=\\]\\]"
  local ok, err = pcall(vim.cmd, ("silent vimgrep /%s/gj %s/**/*.md"):format(pattern, vim.fn.fnameescape(cfg.vault)))
  if not ok then
    local msg = tostring(err):match("E480") and "no backlinks to " .. id or tostring(err)
    return vim.notify("yajna: " .. msg, vim.log.levels.INFO)
  end
  vim.cmd.copen()
end

--- Buffer-local keymaps for a markdown buffer inside a yajna repo.
function M.attach(buf)
  local map = function(lhs, rhs, desc)
    vim.keymap.set("n", lhs, rhs, { buffer = buf, desc = desc, silent = true })
  end
  map("gf", function()
    if not M.follow() then
      pcall(vim.cmd, "normal! gf")
    end
  end, "yajna: follow link or citation (gf)")
  map("<C-]>", function()
    if not M.follow() then
      pcall(vim.cmd, "normal! <C-]>")
    end
  end, "yajna: follow link or citation")
  map("K", function()
    if M.hover() then
      return
    end
    if #vim.lsp.get_clients({ bufnr = buf }) > 0 then
      vim.lsp.buf.hover()
    else
      pcall(vim.cmd, "normal! K")
    end
  end, "yajna: the reference under the cursor (K)")
  if vim.bo[buf].completefunc == "" then
    vim.bo[buf].completefunc = "v:lua.require'yajna'.complete"
  end
  map("<localleader>yf", M.find, "yajna: find a page")
  map("<localleader>yb", M.backlinks, "yajna: backlinks")
end

return M
