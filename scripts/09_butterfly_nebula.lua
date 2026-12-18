-- Butterfly Nebula (UnrealHero) - aus Razer-Chroma-Studio-Effekt nach Lua umgesetzt.
-- Ebenen werden von unten nach oben ueberlagert; Tasten-Zuordnung wie in Chroma (Zeile/Spalte der Razer-Matrix).
-- Nicht uebernommen: Bildschirm-Ambient (kein Screen-Capture), Effekte nur fuer andere Geraete, Audio-Meter ist simuliert.
local LAYERS = {
  {fx="spectrum", name="Spectrum Cycling", alpha=1.0, keys={"#","+",",","-",".","0","1","2","3","4","5","6","7","8","9","<","^","a","b","backspace","c","capslock","d","down","e","end","enter","escape","f","f1","f10","f11","f12","f2","f3","f4","f5","f6","f7","f8","f9","fn","g","h","home","i","insert","j","k","l","lalt","lctrl","left","lshift","lwin","m","menu","mnext","mplay","mprev","n","n*","n+","n-","n.","n/","n0","n2","n3","n4","n5","n6","n7","n8","n9","nenter","numlock","o","p","pagedown","pageup","pause","printscreen","q","r","ralt","rctrl","right","rshift","s","scrolllock","space","t","tab","u","v","w","x","y","z","´","ß","ä","ö","ü"}, start="auto", angle=90, speed=5, width=100, split=false, dur="medium", cols={{255,24,255,100},{255,16,16,100},{255,128,0,100},{239,255,0,100},{223,255,0,100},{0,255,0,100},{0,255,255,100},{24,88,255,100},{24,88,255,100},{255,24,255,100}}, stops={0.0,0.18,0.28,0.35,0.42,0.49,0.52,0.64,0.77,1.0}},
  {fx="static", name="Static", alpha=1.0, keys={"+",",","-",".","0","4","5","6","8","9","backspace","f","f10","f11","f12","f3","f4","f5","f6","f7","f8","f9","fn","g","h","insert","j","menu","o","p","printscreen","ralt","rctrl","v","´","ß","ä","ö","ü"}, start="auto", angle=90, speed=5, width=100, split=false, cols={{0,0,0,100}}},
  {fx="wave", name="Wave", alpha=1.0, bg=true, start="auto", angle=90, speed=15, width=100, split=true, cols={{0,0,0,0},{0,0,0,0},{102,102,102,100},{0,0,0,0},{0,0,0,0},{0,0,0,0}}, stops={0.0,0.25,0.5,0.75,0.8,0.84}},
  {fx="wave", name="Wave", alpha=1.0, bg=true, start="auto", angle=270, speed=0, width=100, split=false, cols={{0,0,0,100},{0,0,0,0},{0,0,0,100}}, stops={0.0,0.49,1.0}},
  {fx="starlight", name="Starlight", alpha=1.0, keys={"#","+",",","-",".","0","1","2","3","4","5","6","7","8","9","<","^","a","b","backspace","c","d","down","e","end","enter","escape","f","f10","f11","f12","f2","f3","f4","f5","f6","f7","f8","f9","fn","g","h","home","i","j","k","l","lalt","lctrl","left","lwin","m","menu","mnext","mprev","n","n*","n+","n-","n.","n/","n0","n2","n3","n5","n6","n7","n8","n9","nenter","numlock","o","p","pagedown","pageup","pause","printscreen","q","r","rctrl","right","rshift","s","scrolllock","space","t","tab","u","v","w","x","y","z","´","ß","ä","ö","ü"}, start="auto", angle=90, speed=5, width=100, split=false, dur="medium", cols={{255,255,255,100},{255,255,255,100}}, stops={0.0,1.0}},
  {fx="reactive", name="Reactive", alpha=1.0, keys={"#","+",",","-",".","0","1","2","3","4","5","6","7","8","9","<","^","a","b","backspace","c","capslock","d","down","e","end","enter","escape","f","f1","f10","f11","f12","f2","f3","f4","f5","f6","f7","f8","f9","fn","g","h","home","i","insert","j","k","l","lalt","lctrl","left","lshift","lwin","m","menu","mnext","mprev","n","n*","n+","n-","n.","n/","n0","n2","n3","n4","n5","n6","n7","n8","n9","nenter","numlock","o","p","pagedown","pageup","pause","printscreen","q","r","ralt","rctrl","right","rshift","s","scrolllock","space","t","tab","u","v","w","x","y","z","´","ß","ä","ö","ü"}, start="auto", angle=90, speed=5, width=100, split=false, dur="medium", cols={{255,255,255,100},{0,0,0,0}}}
}

-- ===== Mini-Engine fuer Chroma-Ebenen (static, spectrum, wave, reactive, ripple, starlight, audiometer) =====
local DAUER = { short = 0.6, medium = 1.2, long = 2.4 }
local t, ids, pos, W, H = 0, nil, {}, 1, 1
local state = {}                     -- pro Ebene: Reaktiv-Alter, Ringe, Sterne
local pressed = {}

local function lerp(a, b, k) return a + (b - a) * k end

-- Verlauf an Stelle u (0..1) -> r,g,b,a (a 0..1); transparente Stuetzstellen blenden aus
local function grad(L, u)
  local c, s = L.cols, L.stops
  local n = #c
  if n == 0 then return 0, 0, 0, 0 end
  if n == 1 then return c[1][1], c[1][2], c[1][3], c[1][4] / 100 end
  u = math.max(0, math.min(1, u))
  local i, k = 1, 0
  if s then
    if u <= s[1] then i, k = 1, 0
    elseif u >= s[n] then i, k = n - 1, 1
    else
      while s[i + 1] < u do i = i + 1 end
      k = (u - s[i]) / math.max(1e-6, s[i + 1] - s[i])
    end
  else
    local f = u * (n - 1); i = math.min(n - 1, math.floor(f) + 1); k = f - (i - 1)
  end
  local a, b = c[i], c[i + 1]
  local aa, ab = a[4] / 100, b[4] / 100
  local al = lerp(aa, ab, k)
  if al <= 0 then return 0, 0, 0, 0 end
  -- Farbe nach Deckkraft gewichten, damit Transparent nicht ins Schwarz zieht
  local wa, wb = aa * (1 - k), ab * k
  local ws = wa + wb
  if ws <= 0 then return a[1], a[2], a[3], 0 end
  return (a[1] * wa + b[1] * wb) / ws, (a[2] * wa + b[2] * wb) / ws, (a[3] * wa + b[3] * wb) / ws, al
end

local function inlayer(L, key)
  if L.bg then return true end
  L.set = L.set or (function() local m = {}; for _, k in ipairs(L.keys) do m[k] = true end; return m end)()
  return L.set[key]
end

local function init()
  ids = leds.keys()
  W, H = leds.size(); W = math.max(W, 1); H = math.max(H, 1)
  for _, k in ipairs(ids) do local x, y = leds.pos(k); pos[k] = { x, y } end
  for i, L in ipairs(LAYERS) do state[i] = { age = {}, rings = {}, stars = {}, acc = 0 } end
end

function on_key_down(key)
  if not ids then return end
  pressed[#pressed + 1] = key
end

local function layer_color(i, L, key, dt)
  local fx, st = L.fx, state[i]
  local x, y = pos[key][1] / W, pos[key][2] / H
  if fx == 'static' then
    local c = L.cols[1] or { 0, 0, 0, 0 }
    return c[1], c[2], c[3], c[4] / 100
  elseif fx == 'spectrum' then
    local u = (t * L.speed / 40) % 1
    if #L.cols > 0 then return grad(L, u) end
    local r, g, b = color.hsv(u, 1, 1); return r, g, b, 1
  elseif fx == 'wave' then
    local a = math.rad(L.angle)
    local dx, dy = math.cos(a), math.sin(a)
    local px = x
    if L.split then px = math.abs(x - 0.5) * 2 end
    local proj = (px * dx + y * dy * 0.6)
    local u = (proj * 100 / L.width - t * L.speed / 40) % 1
    return grad(L, u)
  elseif fx == 'reactive' then
    local age = st.age[key]
    if not age then return 0, 0, 0, 0 end
    local u = age / (DAUER[L.dur or 'medium'] or 1.2)
    if u >= 1 then return 0, 0, 0, 0 end
    local r, g, b, al = grad(L, u)
    -- zweite Farbe transparent => einfach ausblenden
    return r, g, b, al
  elseif fx == 'starlight' then
    local s = st.stars[key]
    if not s then return 0, 0, 0, 0 end
    local u = s.age / s.life
    if u >= 1 then return 0, 0, 0, 0 end
    local r, g, b, al = grad(L, s.mix)
    return r, g, b, al * math.sin(math.pi * u)
  elseif fx == 'ripple' then
    local best_a, br, bg, bb = 0, 0, 0
    local ringw = math.max(1.5, L.width / 100 * 2.5)
    for _, rg in ipairs(st.rings) do
      local d = math.sqrt((pos[key][1] - rg.x) ^ 2 + (pos[key][2] - rg.y) ^ 2)
      local u = (rg.r - d) / ringw
      if u >= 0 and u <= 1 then
        local r, g, b, al = grad(L, u)
        al = al * (1 - rg.r / rg.max)
        if al > best_a then best_a, br, bg, bb = al, r, g, b end
      end
    end
    return br, bg, bb, best_a
  elseif fx == 'audiometer' then
    local lvl = st.levels and st.levels[math.floor(pos[key][1] + 0.5)] or 0
    local h = 1 - y
    if h <= lvl then
      local r, g, b, al = grad(L, h)
      return r, g, b, (al > 0 and al or 1)
    end
    return 0, 0, 0, 0
  end
  return 0, 0, 0, 0
end

local function advance(i, L, dt)
  local st = state[i]
  if L.fx == 'reactive' then
    for k, a in pairs(st.age) do st.age[k] = a + dt end
  elseif L.fx == 'ripple' then
    for j = #st.rings, 1, -1 do
      local rg = st.rings[j]; rg.r = rg.r + dt * L.speed * 0.7
      if rg.r > rg.max then table.remove(st.rings, j) end
    end
  elseif L.fx == 'starlight' then
    for k, s in pairs(st.stars) do
      s.age = s.age + dt
      if s.age >= s.life then st.stars[k] = nil end
    end
    local pool = L.keys or ids
    st.acc = st.acc + dt * (L.density or 10) * #pool / 40
    while st.acc >= 1 do
      st.acc = st.acc - 1
      local k = pool[math.random(#pool)]
      if not st.stars[k] then
        local base = DAUER[L.dur or 'medium'] or 1.2
        st.stars[k] = { age = 0, life = base * (0.6 + 0.8 * math.random()), mix = math.random() }
      end
    end
  elseif L.fx == 'audiometer' then
    st.levels = st.levels or {}
    for c = 0, math.floor(W) + 1 do
      local target = 0.5 + 0.5 * math.sin(t * (2 + (c % 5) * 0.7) + c * 1.3) * math.sin(t * 0.9 + c)
      local boost = L.boost or 1
      st.levels[c] = lerp(st.levels[c] or 0, math.max(0, math.min(1, target * boost)), math.min(1, dt * 10))
    end
  end
end

function on_tick(dt)
  if not ids then init() end
  t = t + dt
  for i, L in ipairs(LAYERS) do
    local st = state[i]
    if L.fx == 'reactive' or L.fx == 'ripple' then
      for _, k in ipairs(pressed) do
        if L.start ~= 'onselectedkeypress' or inlayer(L, k) then
          if L.fx == 'reactive' then
            if inlayer(L, k) then st.age[k] = 0 end
          else
            st.rings[#st.rings + 1] = { x = pos[k][1], y = pos[k][2], r = 0, max = W + math.max(1.5, L.width / 100 * 2.5) }
          end
        end
      end
    end
    advance(i, L, dt)
  end
  pressed = {}
  for _, key in ipairs(ids) do
    local r, g, b = 0, 0, 0
    for i, L in ipairs(LAYERS) do
      if inlayer(L, key) then
        local cr, cg, cb, a = layer_color(i, L, key, dt)
        a = a * (L.alpha or 1)
        if a > 0 then
          r, g, b = lerp(r, cr, a), lerp(g, cg, a), lerp(b, cb, a)
        end
      end
    end
    leds.set(key, r, g, b)
  end
end
