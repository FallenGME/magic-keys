-- Aurora Borealis: Aurora Borealis (UnrealHero) – Nordlicht-Wellen, Razer-Chroma-Effekt umgesetzt.
-- Aus Razer Chroma Studio übernommen. Formen sind für eine Volltastatur entworfen und werden auf kleinere Tastaturen übertragen.
-- Audio-Pegel: echter Pegel dessen, was Windows gerade abspielt (Stille = aus).
local LAYERS = {
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=90, speed=4, width=100, split=true, cols={{1,1,20,100},{18,2,31,100},{1,1,20,100}}, stops={0.0,0.5,1.0}, keys={"#","+",",",".","0","1","2","3","4","5","6","7","8","9","<","^","a","b","c","capslock","d","delete","down","e","end","f","f1","f10","f11","f12","f2","f3","f4","f5","f6","f7","f8","f9","fn","g","h","home","i","insert","j","k","l","lctrl","left","lshift","lwin","m","menu","mmute","mplay","n","n*","n+","n-","n.","n/","n1","n2","n3","n4","n5","n6","n7","n8","n9","numlock","o","p","pagedown","pageup","pause","printscreen","q","r","ralt","rctrl","right","s","scrolllock","t","tab","u","up","v","w","x","y","z","´","ß","ä","ö","ü"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=90, speed=4, width=100, split=true, cols={{1,1,20,100},{18,2,31,100},{1,1,20,100}}, stops={0.0,0.51,1.0}, keys={"#","+",",",".","0","1","2","3","4","5","6","7","8","9","<","^","a","b","c","capslock","d","delete","down","e","end","f","f1","f10","f11","f12","f2","f3","f4","f5","f6","f7","f8","f9","fn","g","h","home","i","insert","j","k","l","lctrl","left","lshift","lwin","m","menu","mmute","mplay","n","n*","n+","n-","n.","n/","n1","n2","n3","n4","n5","n6","n7","n8","n9","numlock","o","p","pagedown","pageup","pause","printscreen","q","r","ralt","rctrl","right","s","scrolllock","t","tab","u","up","v","w","x","y","z","´","ß","ä","ö","ü"}, fit=true},
  -- Ripple
  {fx="ripple", alpha=1.0, start="onselectedkeypress", angle=90, speed=10, width=300, split=false, cols={{44,5,76,100}}, stops={0.0}, keys={"#","+",",",".","0","1","2","3","4","5","6","7","8","9","<","^","a","b","c","capslock","d","delete","down","e","end","f","f1","f10","f11","f12","f2","f3","f4","f5","f6","f7","f8","f9","fn","g","h","home","i","insert","j","k","l","lctrl","left","lshift","lwin","m","menu","mmute","mplay","n","n*","n+","n-","n.","n/","n1","n2","n3","n4","n5","n6","n7","n8","n9","numlock","o","p","pagedown","pageup","pause","printscreen","q","r","ralt","rctrl","right","s","scrolllock","t","tab","u","up","v","w","x","y","z","´","ß","ä","ö","ü"}, fit=true},
  -- Audio Meter
  {fx="audiometer", alpha=1.0, start="auto", angle=90, speed=5, width=100, split=false, boost=1.5, cols={{1,1,20,100},{103,11,181,100}}, stops={0.0,1.0}, keys={"#","+",",",".","0","1","2","3","4","5","6","7","8","9","<","^","a","b","c","capslock","d","delete","down","e","end","f","f1","f10","f11","f12","f2","f3","f4","f5","f6","f7","f8","f9","fn","g","h","home","i","insert","j","k","l","lctrl","left","lshift","lwin","m","menu","mmute","mplay","n","n*","n+","n-","n.","n/","n1","n2","n3","n4","n5","n6","n7","n8","n9","numlock","o","p","pagedown","pageup","pause","printscreen","q","r","ralt","rctrl","right","s","scrolllock","t","tab","u","up","v","w","x","y","z","´","ß","ä","ö","ü"}, fit=true},
  -- Starlight
  {fx="starlight", alpha=1.0, start="auto", angle=90, speed=5, width=100, split=false, dur="medium", density=10, cols={{69,69,69,100}}, stops={0.0}, keys={"#","+",",",".","0","1","2","3","4","5","6","7","8","9","<","^","a","b","c","capslock","d","delete","down","e","end","f","f1","f10","f11","f12","f2","f3","f4","f5","f6","f7","f8","f9","fn","g","h","home","i","insert","j","k","l","lctrl","left","lshift","lwin","m","menu","mmute","mplay","n","n*","n+","n-","n.","n/","n1","n2","n3","n4","n5","n6","n7","n8","n9","numlock","o","p","pagedown","pageup","pause","printscreen","q","r","ralt","rctrl","right","s","scrolllock","t","tab","u","up","v","w","x","y","z","´","ß","ä","ö","ü"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=95, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.01,0.2,0.4,0.75,1.0}, keys={"6","capslock","f6","mmute","n7","ralt","w"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=146, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.06,0.2,0.4,0.75,1.0}, keys={"4","8","f5","pagedown","up"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=170, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.04,0.2,0.4,0.75,1.0}, keys={"9","e","f7","menu","n*","n4"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=90, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.07,0.2,0.4,0.75,1.0}, keys={"3","f8","fn","n-","n8"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=154, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.05,0.2,0.4,0.75,1.0}, keys={"5","f9","left","n9","tab"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=16, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.56,0.75,1.0}, keys={"+","f12","h","i","lwin"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=126, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.05,0.2,0.4,0.75,1.0}, keys={"2","7","n/","q","rctrl"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=8, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.53,0.75,1.0}, keys={"b","k","scrolllock","ß"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=61, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.57,0.75,1.0}, keys={"f","home","n","o","pause","y","´"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=1, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.54,0.75,1.0}, keys={"d","m","z","ä"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=90, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.42,0.75,1.0}, keys={"c","lctrl","printscreen","u","ü"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=27, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.56,0.75,1.0}, keys={"g","insert","l","p"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=41, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.59,0.75,1.0}, keys={"delete","j","v","x","ö"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=95, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.0,0.2,0.4,0.75,1.0}, keys={"6","capslock","f6","mmute","n7","ralt","w"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=146, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.08,0.2,0.4,0.75,1.0}, keys={"4","8","f5","pagedown","up"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=170, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.07,0.2,0.4,0.75,1.0}, keys={"9","e","f7","menu","n*","n4"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=90, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.09,0.2,0.4,0.75,1.0}, keys={"3","f8","fn","n-","n8"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=154, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.07,0.2,0.4,0.75,1.0}, keys={"5","f9","left","n9","tab"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=16, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.53,0.75,1.0}, keys={"+","f12","h","i","lwin"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=126, speed=6, width=100, split=false, cols={{0,0,0,0},{0,0,0,0},{150,255,108,100},{150,255,108,100},{0,0,0,0}}, stops={0.06,0.2,0.4,0.75,1.0}, keys={"2","7","n/","q","rctrl"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=61, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.54,0.75,1.0}, keys={"f","home","n","o","pause","y","´"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=1, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.52,0.75,1.0}, keys={"d","m","z","ä"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=90, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.4,0.75,1.0}, keys={"c","lctrl","printscreen","u","ü"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=27, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.53,0.75,1.0}, keys={"g","insert","l","p"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=41, speed=15, width=100, split=false, cols={{0,0,0,0},{240,12,255,100},{240,12,255,100},{240,12,255,100},{0,0,0,0}}, stops={0.0,0.25,0.55,0.75,1.0}, keys={"delete","j","v","x","ö"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=0, speed=15, width=300, split=false, cols={{0,0,0,0},{255,255,255,100},{0,0,0,0},{0,0,0,0}}, stops={0.08,0.22,0.38,0.6}, keys={"2","d","f2","w","y"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=0, speed=15, width=300, split=false, cols={{0,0,0,0},{255,255,255,100},{0,0,0,0},{0,0,0,0}}, stops={0.59,0.74,0.88,0.99}, keys={"7","b","f6","j","z"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=0, speed=15, width=300, split=false, cols={{0,0,0,0},{255,255,255,100},{0,0,0,0},{0,0,0,0}}, stops={0.34,0.48,0.66,0.86}, keys={".","f10","fn","p","ß","ä"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=0, speed=15, width=300, split=false, cols={{0,0,0,0},{255,255,255,100},{0,0,0,0}}, stops={0.75,0.87,1.0}, keys={"down","end","home","scrolllock","up"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=0, speed=15, width=300, split=false, cols={{0,0,0,0},{255,255,255,100},{0,0,0,0},{0,0,0,0}}, stops={0.08,0.22,0.38,0.61}, keys={"2","d","f2","w","y"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=0, speed=15, width=300, split=false, cols={{0,0,0,0},{255,255,255,100},{0,0,0,0},{0,0,0,0}}, stops={0.59,0.74,0.88,0.97}, keys={"7","b","f6","j","z"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=0, speed=15, width=300, split=false, cols={{0,0,0,0},{255,255,255,100},{0,0,0,0},{0,0,0,0}}, stops={0.34,0.48,0.66,0.83}, keys={".","f10","fn","p","ß","ä"}, fit=true},
  -- Wave
  {fx="wave", alpha=1.0, start="auto", angle=0, speed=15, width=300, split=false, cols={{0,0,0,0},{0,0,0,0},{255,255,255,100},{0,0,0,0}}, stops={0.41,0.75,0.87,1.0}, keys={"down","end","home","scrolllock","up"}, fit=true},
  -- Reactive
  {fx="reactive", alpha=1.0, start="auto", angle=90, speed=5, width=100, split=false, dur="medium", cols={{0,255,0,100},{0,0,0,0}}, keys={"#","+",",",".","0","1","2","3","4","5","6","7","8","9","<","^","a","b","c","capslock","d","delete","down","e","end","f","f1","f10","f11","f12","f2","f3","f4","f5","f6","f7","f8","f9","fn","g","h","home","i","insert","j","k","l","lctrl","left","lshift","lwin","m","menu","mmute","mplay","n","n*","n+","n-","n.","n/","n1","n2","n3","n4","n5","n6","n7","n8","n9","numlock","o","p","pagedown","pageup","pause","printscreen","q","r","ralt","rctrl","right","s","scrolllock","t","tab","u","up","v","w","x","y","z","´","ß","ä","ö","ü"}, fit=true}
}

-- ===== Mini-Engine fuer Chroma-Ebenen (static, breathing, spectrum, wave, colorwheel, reactive, ripple, starlight, audiometer, event) =====
local DAUER = { short = 0.6, medium = 1.2, long = 2.4 }
local t, ids, pos, W, H = 0, nil, {}, 1, 1
local state = {}                     -- pro Ebene: Reaktiv-Alter, Ringe, Sterne
local pressed = {}
local released = {}
local held = {}
local mkeys = nil                    -- Tasten, deren Farbe die Maus uebernimmt (Mitte = Mausrad, rechts = Logo)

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
  if not L.set then
    local m = {}
    if L.fit and leds.ref and ids then
      -- Form aus einer Vorlage (Razer-Volltastatur) auf diese Tastatur uebertragen: eine Taste gehoert zur Ebene,
      -- wenn die Vorlagen-Taste an derselben relativen Stelle dazugehoert. Auf der Vorlage selbst aendert sich nichts.
      local want = {}
      for _, k in ipairs(L.keys) do want[k] = true end
      local ref, rw, rh = leds.ref()
      for _, k in ipairs(ids) do
        local x, y = pos[k][1] / W, pos[k][2] / H
        local best, bd = nil, 1e9
        for rk, p in pairs(ref) do
          local d = (p[1] / rw - x) ^ 2 + (p[2] / rh - y) ^ 2
          if d < bd then best, bd = rk, d end
        end
        if best and want[best] then m[k] = true end
      end
    else
      for _, k in ipairs(L.keys) do m[k] = true end
    end
    L.set = m
  end
  return L.set[key]
end

-- Ebenen, die erst per Tastendruck starten (start ~= auto) und mit once=true nach einem Durchlauf enden
local GATED = { static = true, breathing = true, spectrum = true, wave = true, colorwheel = true, starlight = true, audiometer = true }
local function gated(L) return GATED[L.fx] and L.start ~= nil and L.start ~= 'auto' end

-- Sekunden, bis eine Welle einmal ueber alle Tasten der Ebene gelaufen ist
local function wave_span(L)
  local a = math.rad(L.angle); local dx, dy = math.cos(a), math.sin(a); local m = 0
  for _, k in ipairs(ids) do
    if inlayer(L, k) then
      local px = pos[k][1] / W
      if L.split then px = math.abs(px - 0.5) * 2 end
      m = math.max(m, (px * dx + pos[k][2] / H * dy * 0.6) * 100 / L.width)
    end
  end
  return (m + 1) * 40 / math.max(1, L.speed)
end

local function init()
  ids = leds.keys()
  W, H = leds.size(); W = math.max(W, 1); H = math.max(H, 1)
  for _, k in ipairs(ids) do local x, y = leds.pos(k); pos[k] = { x, y } end
  for i, L in ipairs(LAYERS) do state[i] = { age = {}, rings = {}, stars = {}, acc = 0, on = {}, solid = {}, started = false } end
end

function on_key_down(key)
  if not ids then return end
  pressed[#pressed + 1] = key
  held[key] = true
end

function on_key_up(key)
  if not ids then return end
  released[#released + 1] = key
  held[key] = nil
end

-- Ereignis-Ebenen: welche Tasten leuchten, wenn "key" der Ausloeser ist
local function targets(L, key)
  local tg = L.target or 'self'
  if tg == 'all' or not key then return ids end
  if tg == 'row' then
    local out = {}
    for _, k in ipairs(ids) do if math.abs(pos[k][2] - pos[key][2]) < 0.45 then out[#out + 1] = k end end
    return out
  elseif tg == 'near' then
    local out = {}
    for _, k in ipairs(ids) do
      if math.sqrt((pos[k][1] - pos[key][1]) ^ 2 + (pos[k][2] - pos[key][2]) ^ 2) <= 2.3 then out[#out + 1] = k end
    end
    return out
  end
  return { key }
end

local function fire(L, st, list)
  for _, k in ipairs(list) do
    if L.mode == 'solid' then st.solid[k] = true else st.age[k] = 0 end
  end
end

local function event_tick(L, st, dt)
  local trig = L.trigger or 'keydown'
  local function pass(k) return L.start ~= 'onselectedkeypress' or inlayer(L, k) end
  if trig == 'keydown' then
    for _, k in ipairs(pressed) do if pass(k) then fire(L, st, targets(L, k)) end end
  elseif trig == 'keyup' then
    for _, k in ipairs(released) do if pass(k) then fire(L, st, targets(L, k)) end end
  elseif trig == 'toggle' then
    for _, k in ipairs(pressed) do
      if pass(k) then for _, tk in ipairs(targets(L, k)) do st.on[tk] = not st.on[tk] end end
    end
  elseif trig == 'hold' then
    st.hold = {}
    for k in pairs(held) do if pass(k) then for _, tk in ipairs(targets(L, k)) do st.hold[tk] = true end end end
  elseif trig == 'interval' then
    st.acc = st.acc + dt
    if st.acc >= (L.every or 3) then st.acc = 0; fire(L, st, ids) end
  elseif trig == 'start' then
    if not st.started then st.started = true; fire(L, st, ids) end
  end
  for k, a in pairs(st.age) do st.age[k] = a + dt end
end

local function layer_color(i, L, key, dt)
  local fx, st = L.fx, state[i]
  local x, y = pos[key][1] / W, pos[key][2] / H
  local t = t
  if gated(L) then
    if not st.run then return 0, 0, 0, 0 end
    t = st.run                          -- eigene Zeit ab dem ausloesenden Tastendruck
  end
  if fx == 'static' then
    local c = L.cols[1] or { 0, 0, 0, 0 }
    return c[1], c[2], c[3], c[4] / 100
  elseif fx == 'breathing' then
    local c = L.cols[1] or { 255, 255, 255, 100 }
    local k = 0.5 + 0.5 * math.sin(t * L.speed / 6 - math.pi / 2)
    return c[1], c[2], c[3], (c[4] / 100) * k * k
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
    if (L.pause or 0) > 0 and not gated(L) then  -- Durchlauf, dann Pause (Sekunden), dann von vorn
      st.span = st.span or wave_span(L)
      t = t % (st.span + L.pause)
      if t > st.span then return 0, 0, 0, 0 end
      local u = proj * 100 / L.width - t * L.speed / 40 + 1
      if u < 0 or u > 1 then return 0, 0, 0, 0 end
      return grad(L, u)
    end
    if L.once then                      -- ein einzelner Durchlauf: die Welle laeuft einmal ueber die Ebene
      local u = proj * 100 / L.width - t * L.speed / 40 + 1
      if u < 0 or u > 1 then return 0, 0, 0, 0 end
      return grad(L, u)
    end
    local u = (proj * 100 / L.width - t * L.speed / 40) % 1
    return grad(L, u)
  elseif fx == 'colorwheel' then
    local cx, cy = (L.cx or 0.5) * W, (L.cy or 0.5) * H
    local a = math.atan(pos[key][2] - cy, pos[key][1] - cx) / (2 * math.pi)
    return grad(L, (a + t * L.speed / 100) % 1)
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
  elseif fx == 'event' then
    local c1 = L.cols[1] or { 255, 255, 255, 100 }
    if st.on[key] or st.solid[key] or (st.hold and st.hold[key]) then return c1[1], c1[2], c1[3], c1[4] / 100 end
    local age = st.age[key]
    if not age then return 0, 0, 0, 0 end
    local u = age / (DAUER[L.dur or 'medium'] or 1.2)
    if u >= 1 then return 0, 0, 0, 0 end
    if #L.cols >= 2 then return grad(L, u) end
    return c1[1], c1[2], c1[3], (c1[4] / 100) * (1 - u)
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
    -- echter Pegel: Frequenzbaender von dem, was Windows gerade abspielt (tief links, hoch rechts); Stille = aus
    st.levels = st.levels or {}
    local n = math.floor(W) + 1
    for c = 0, n do
      local v = (audio and audio.band) and audio.band(c / n) or 0
      st.levels[c] = math.max(0, math.min(1, v * (L.boost or 1)))
    end
  end
  if gated(L) then
    for _, k in ipairs(pressed) do
      if L.start == 'onkeypress' or inlayer(L, k) then st.run = 0 end
    end
    if st.run then
      st.run = st.run + dt
      if L.once then
        if not st.span then             -- Dauer eines Durchlaufs
          st.span = L.fx == 'wave' and wave_span(L) or 40 / math.max(1, L.speed)
        end
        if st.run > st.span then st.run = nil end
      end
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
    if L.fx == 'event' then event_tick(L, st, dt) end
    advance(i, L, dt)
  end
  pressed = {}
  released = {}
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
    if mkeys and (key == mkeys[1] or key == mkeys[2]) then mkeys[key] = { r, g, b } end
  end
  -- Maus zeigt dieselbe Animation: Mausrad = Farbe der Tastaturmitte, Logo = Farbe rechts
  if mouse and mouse.set then
    if not mkeys then
      local function nearest(fx, fy)
        local best, bd = nil, 1e9
        for _, k in ipairs(ids) do
          local d = (pos[k][1] / W - fx) ^ 2 + (pos[k][2] / H - fy) ^ 2
          if d < bd then best, bd = k, d end
        end
        return best
      end
      mkeys = { nearest(0.45, 0.5), nearest(0.85, 0.5) }
    else
      for n = 1, 2 do local c = mkeys[mkeys[n]]; if c then mouse.set(n, c[1], c[2], c[3]) end end
    end
  end
end
