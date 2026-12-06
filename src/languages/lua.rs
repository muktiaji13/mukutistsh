use crate::error::{MuktiError, Result};
use crate::languages::{effective_project_dir, run_block_command, PreparedEnv};
use crate::runtime::process::ProcessOutput;

const LUA_RUNNER: &str = r##"-- Pure-Lua minimal JSON codec + Mukti SDK (compatible with Lua 5.1/LuaJIT through Lua 5.5)
local proj_dir = os.getenv("MUKTI_PROJECT_DIR") or ""
if proj_dir ~= "" then
  package.path = proj_dir .. "/?.lua;" .. proj_dir .. "/?/init.lua;"
    .. proj_dir .. "/lua_modules/share/lua/5.4/?.lua;"
    .. proj_dir .. "/lua_modules/share/lua/5.1/?.lua;"
    .. package.path
end

local json = {}

local function skip_ws(s, pos)
  return s:match("^%s*()", pos)
end

local parse_value

local function parse_string(s, pos)
  pos = pos + 1 -- skip opening '"'
  local buf = {}
  while pos <= #s do
    local c = s:sub(pos, pos)
    if c == '"' then
      return table.concat(buf), pos + 1
    elseif c == '\\' then
      local esc = s:sub(pos + 1, pos + 1)
      local map = { ['"'] = '"', ['\\'] = '\\', ['/'] = '/', b = '\b', f = '\f', n = '\n', r = '\r', t = '\t' }
      buf[#buf + 1] = map[esc] or esc
      pos = pos + 2
    else
      buf[#buf + 1] = c
      pos = pos + 1
    end
  end
  error("unterminated JSON string")
end

local function parse_array(s, pos)
  pos = skip_ws(s, pos + 1)
  local arr = {}
  if s:sub(pos, pos) == ']' then return arr, pos + 1 end
  while true do
    local val
    val, pos = parse_value(s, pos)
    arr[#arr + 1] = val
    pos = skip_ws(s, pos)
    local sep = s:sub(pos, pos)
    if sep == ']' then return arr, pos + 1 end
    if sep ~= ',' then error("expected ',' or ']' in array at " .. pos) end
    pos = skip_ws(s, pos + 1)
  end
end

local function parse_object(s, pos)
  pos = skip_ws(s, pos + 1)
  local obj = {}
  if s:sub(pos, pos) == '}' then return obj, pos + 1 end
  while true do
    if s:sub(pos, pos) ~= '"' then error("expected string key at " .. pos) end
    local key
    key, pos = parse_string(s, pos)
    pos = skip_ws(s, pos)
    if s:sub(pos, pos) ~= ':' then error("expected ':' at " .. pos) end
    pos = skip_ws(s, pos + 1)
    local val
    val, pos = parse_value(s, pos)
    obj[key] = val
    pos = skip_ws(s, pos)
    local sep = s:sub(pos, pos)
    if sep == '}' then return obj, pos + 1 end
    if sep ~= ',' then error("expected ',' or '}' in object at " .. pos) end
    pos = skip_ws(s, pos + 1)
  end
end

parse_value = function(s, pos)
  pos = skip_ws(s, pos)
  local c = s:sub(pos, pos)
  if c == '"' then return parse_string(s, pos)
  elseif c == '[' then return parse_array(s, pos)
  elseif c == '{' then return parse_object(s, pos)
  elseif s:sub(pos, pos + 3) == "true" then return true, pos + 4
  elseif s:sub(pos, pos + 4) == "false" then return false, pos + 5
  elseif s:sub(pos, pos + 3) == "null" then return nil, pos + 4
  else
    local num_str, next_pos = s:match("^([+-]?%d+%.?%d*[eE]?[+-]?%d*)()", pos)
    if num_str and #num_str > 0 then
      return tonumber(num_str), next_pos
    end
    error("unexpected JSON token at " .. pos)
  end
end

function json.decode(s)
  if not s or s:match("^%s*$") then return nil end
  local v = parse_value(s, 1)
  return v
end

local function escape_str(s)
  return '"' .. s:gsub('[\\"%c]', function(c)
    local map = { ['\\'] = '\\\\', ['"'] = '\\"', ['\n'] = '\\n', ['\r'] = '\\r', ['\t'] = '\\t' }
    return map[c] or string.format("\\u%04x", c:byte())
  end) .. '"'
end

function json.encode(v)
  local t = type(v)
  if v == nil then return "null"
  elseif t == "boolean" then return v and "true" or "false"
  elseif t == "number" then return tostring(v)
  elseif t == "string" then return escape_str(v)
  elseif t == "table" then
    local n = #v
    local count = 0
    for _ in pairs(v) do count = count + 1 end
    if count == 0 then return "{}" end
    if count == n then
      local parts = {}
      for i = 1, n do parts[i] = json.encode(v[i]) end
      return "[" .. table.concat(parts, ",") .. "]"
    else
      local parts = {}
      for k, val in pairs(v) do
        parts[#parts + 1] = escape_str(tostring(k)) .. ":" .. json.encode(val)
      end
      return "{" .. table.concat(parts, ",") .. "}"
    end
  end
  error("unsupported Lua value type: " .. t)
end

mukti = {
  input = function()
    local p = os.getenv("MUKTI_INPUT_FILE")
    if not p or p == "" then return nil end
    local f = io.open(p, "r")
    if not f then return nil end
    local raw = f:read("*a")
    f:close()
    return json.decode(raw)
  end,
  emit = function(value)
    local p = os.getenv("MUKTI_OUTPUT_FILE")
    if not p or p == "" then return end
    local f = assert(io.open(p, "w"))
    f:write(json.encode(value))
    f:close()
  end,
  args = function()
    return json.decode(os.getenv("MUKTI_ARGS_JSON") or "[]") or {}
  end,
  env = function(key, fallback)
    local v = os.getenv(key)
    if v == nil then return fallback end
    return v
  end,
  log = function(...)
    local items = {}
    for i = 1, select("#", ...) do
      items[i] = tostring(select(i, ...))
    end
    print("[Mukti] " .. table.concat(items, " "))
  end,
  exit = function(code)
    os.exit(code or 0)
  end,
  call = function(script_path, ...)
    local bin = os.getenv("MUKTI_BIN") or "mksh"
    local cmd = string.format('%q run --json --quiet %q', bin, script_path)
    local n = select("#", ...)
    if n > 0 then
      cmd = cmd .. " --"
      for i = 1, n do
        cmd = cmd .. string.format(" %q", tostring(select(i, ...)))
      end
    end
    local pipe = assert(io.popen(cmd, "r"))
    local out = pipe:read("*a")
    pipe:close()
    local decoded = json.decode(out)
    return decoded and decoded.final_output or nil
  end
}

dofile(arg[1])
"##;

pub fn run(ctx: &PreparedEnv<'_>) -> Result<ProcessOutput> {
    let runner_path = ctx.work_dir.join("mukti_lua_runner.lua");
    if !runner_path.exists() {
        std::fs::write(&runner_path, LUA_RUNNER)
            .map_err(|e| MuktiError::io("Failed writing Lua runner", e))?;
    }

    let script_path = ctx.work_dir.join(format!("block_{}.lua", ctx.block.index));
    std::fs::write(&script_path, &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed writing Lua block", e))?;

    let mut extra_env = Vec::new();
    if let Some(proj) = effective_project_dir(ctx) {
        extra_env.push((
            "MUKTI_PROJECT_DIR".into(),
            proj.to_string_lossy().into_owned(),
        ));
    }

    let args = vec![
        runner_path.to_string_lossy().into_owned(),
        script_path.to_string_lossy().into_owned(),
    ];
    run_block_command(&ctx.runtime.executable, &args, extra_env, ctx)
}
