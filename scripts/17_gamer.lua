-- Gamer: WASD glüht wie Lava, Spieltasten leuchten cyan, die Maus macht mit – jeder Druck und Klick blitzt auf und schickt eine Welle los.
-- Mit dem Animations-Editor von RGB Studio erstellt. Ebenen werden von unten nach oben ueberlagert.
-- Die LAYERS-Tabelle kann hier von Hand geaendert oder im Editor wieder geladen werden.
local LAYERS = {
  -- Welle
  {fx="wave", alpha=1.00, start="auto", angle=20, speed=3, width=220, split=false, dur="medium", density=10, boost=1.00, src="cpu", trigger="keydown", target="self", mode="fade", every=3, cols={{18,0,45,100},{0,12,40,100},{18,0,45,100}}, bg=true},
  -- Ring
  {fx="ripple", alpha=1.00, start="onkeypress", angle=0, speed=22, width=140, split=false, dur="medium", density=10, boost=1.00, src="cpu", trigger="keydown", target="self", mode="fade", every=3, cols={{255,70,0,80},{255,0,80,0}}, bg=true},
  -- Statisch
  {fx="static", alpha=1.00, start="auto", angle=0, speed=5, width=100, split=false, dur="medium", density=10, boost=1.00, src="cpu", trigger="keydown", target="self", mode="fade", every=3, cols={{0,150,255,100}}, keys={"q","e","r","f","g","1","2","3","4","5","tab","lshift","lctrl","space","escape"}},
  -- Atmen
  {fx="breathing", alpha=0.45, start="auto", angle=0, speed=8, width=100, split=false, dur="medium", density=10, boost=1.00, src="cpu", trigger="keydown", target="self", mode="fade", every=3, cols={{180,240,255,100}}, keys={"q","e","r","f","g","1","2","3","4","5","tab","lshift","lctrl","space","escape"}},
  -- Welle
  {fx="wave", alpha=1.00, start="auto", angle=0, speed=12, width=45, split=false, dur="medium", density=10, boost=1.00, src="cpu", trigger="keydown", target="self", mode="fade", every=3, cols={{255,0,20,100},{255,110,0,100},{255,0,60,100},{255,0,20,100}}, keys={"w","a","s","d","maus_rad","maus_logo"}},
  -- Ereignis
  {fx="event", alpha=0.40, start="onkeypress", angle=0, speed=5, width=100, split=false, dur="medium", density=10, boost=1.00, src="cpu", trigger="hold", target="self", mode="fade", every=3, cols={{255,255,255,100}}, keys={"w","a","s","d","maus_rad","maus_logo","q","e","r","f","g","1","2","3","4","5","tab","lshift","lctrl","space","escape"}},
  -- Ereignis
  {fx="event", alpha=1.00, start="onselectedkeypress", angle=0, speed=5, width=100, split=false, dur="short", density=10, boost=1.00, src="cpu", trigger="keydown", target="self", mode="fade", every=3, cols={{255,255,255,100},{255,200,120,0}}, keys={"w","a","s","d","maus_rad","maus_logo","q","e","r","f","g","1","2","3","4","5","tab","lshift","lctrl","space","escape"}}
}

-- ===== Mini-Engine fuer Chroma-Ebenen (static, breathing, spectrum, wave, colorwheel, reactive, ripple, starlight, audiometer, equalizer, musicwave, meter, event) =====
local DAUER = { short = 0.6, medium = 1.2, long = 2.4 }
local t, ids, pos, W, H = 0, nil, {}, 1, 1
local state = {}                     -- pro Ebene: Reaktiv-Alter, Ringe, Sterne
local pressed = {}
local released = {}
local held = {}
local mkeys = nil                    -- Tasten, deren Farbe die Maus uebernimmt (Mitte = Mausrad, rechts = Logo)
-- Die Maus als eigene Leuchtflaechen rechts neben der Tastatur. Nennt eine Ebene sie in ihren Tasten, faerben die
-- Ebenen die Maus direkt (sonst uebernimmt sie zwei Tastenfarben). Linksklick = maus_rad, Rechtsklick = maus_logo.
local MAUS = { 'maus_rad', 'maus_logo' }
local mdirect = false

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
  pos.maus_rad, pos.maus_logo = { W + 1.6, H * 0.4 }, { W + 1.6, H * 0.4 + 1.4 }
  for _, L in ipairs(LAYERS) do
    for _, k in ipairs(L.keys or {}) do if k == MAUS[1] or k == MAUS[2] then mdirect = true end end
  end
  for i, L in ipairs(LAYERS) do state[i] = { age = {}, rings = {}, stars = {}, acc = 0, on = {}, solid = {}, started = false } end
end

function on_key_down(key)
  if not ids or not pos[key] then return end -- Taste gibt es auf dieser Tastatur nicht (z. B. Ziffernblock)
  pressed[#pressed + 1] = key
  held[key] = true
end

function on_key_up(key)
  if not ids or not pos[key] then return end
  released[#released + 1] = key
  held[key] = nil
end

-- Maustasten (1 = links, 2 = rechts) wirken wie ein Druck auf die passende Leuchtflaeche der Maus
function on_mouse_down(n) if MAUS[n] then on_key_down(MAUS[n]) end end
function on_mouse_up(n) if MAUS[n] then on_key_up(MAUS[n]) end end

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
  elseif fx == 'meter' then
    local i = st.rank and st.rank[key]
    if not i then return 0, 0, 0, 0 end
    local n = #st.order
    local fill = math.max(0, math.min(1, (st.val or 0) * n - i))
    local r, g, b, al = grad(L, (i + 0.5) / n)
    if al <= 0 then al = 1 end
    return r, g, b, al * (0.12 + 0.88 * fill) -- schwacher Rahmen zeigt, wie lang die Anzeige ist
  elseif fx == 'equalizer' then
    local c = math.floor(pos[key][1] + 0.5)
    local lvl = st.levels and st.levels[c] or 0
    local pk = st.peaks and st.peaks[c] or 0
    local h, step = 1 - y, 1 / H
    if lvl > 0.02 and h <= lvl + step * 0.3 then
      local r, g, b, al = grad(L, h)
      if h > lvl - step * 0.9 then r, g, b = lerp(r, 255, 0.4), lerp(g, 255, 0.4), lerp(b, 255, 0.4) end -- oberste Taste des Balkens heller
      return r, g, b, (al > 0 and al or 1)
    end
    if pk > 0.06 and math.abs(h - pk) < step * 0.6 then return 255, 255, 255, 0.9 end  -- Hoehenmarke
    return 0, 0, 0, 0
  elseif fx == 'musicwave' then
    local d = st.mc and st.mc[key]
    if not d then return 0, 0, 0, 0 end
    local ba, br, bg, bb = 0, 0, 0, 0
    for _, rg in ipairs(st.rings) do
      local off = math.abs(d - rg.front)
      if off < rg.hw then
        local fade = math.max(0, 1 - rg.front / (st.span + rg.hw) * 0.85)
        local r, g, b, al = grad(L, rg.u)
        local a = rg.amp * (1 - off / rg.hw) * fade * al
        if a > ba then ba, br, bg, bb = a, r, g, b end
      end
    end
    return br, bg, bb, ba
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

-- Musik-Wellen: Frequenzbereiche (Anteil an audio.band: 0 = tief ... 1 = hoch). Jeder Bereich schickt bei einem Schlag
-- eine Welle los: Bass gross und langsam, Mitten mittel, Hoehen duenn und schnell. u = Stelle im Farbverlauf der Ebene.
local MW = {
  { a = 0.00, b = 0.28, u = 0.0, v = 0.5, hw = nil, cd = 0.22 },
  { a = 0.30, b = 0.68, u = 0.5, v = 0.85, hw = 1.0, cd = 0.12 },
  { a = 0.70, b = 1.00, u = 1.0, v = 1.3, hw = 0.6, cd = 0.07 },
}
local function bandavg(a, b)
  local s = 0
  for j = 0, 4 do s = s + audio.band(a + (b - a) * j / 4) end
  return s / 5
end

local function mw_setup(L, st)
  -- Entfernung jeder Taste vom Ursprung der Wellen (Mitte oder Richtung), einmal berechnet
  st.mc, st.span = {}, 1
  local dx, dy = math.cos(math.rad(L.angle)), math.sin(math.rad(L.angle))
  local lo, hi = 1e9, -1e9
  for _, k in ipairs(ids) do
    local d
    if L.split then d = math.sqrt((pos[k][1] - W / 2) ^ 2 + ((pos[k][2] - H / 2) * 0.8) ^ 2)
    else d = pos[k][1] * dx + pos[k][2] * dy * 0.8 end
    st.mc[k] = d; lo = math.min(lo, d); hi = math.max(hi, d)
  end
  if L.split then lo = 0 end
  for _, k in ipairs(ids) do st.mc[k] = st.mc[k] - lo end
  st.span = math.max(1, hi - lo)
  st.m = { avg = { 0, 0, 0 }, cd = { 0, 0, 0 }, quiet = 0 }
end

local function mw_advance(L, st, dt)
  if not st.mc then mw_setup(L, st) end
  local m = st.m
  for j = #st.rings, 1, -1 do
    local rg = st.rings[j]
    rg.front = rg.front + dt * rg.v
    if rg.front - rg.hw > st.span then table.remove(st.rings, j) end
  end
  if not (audio and audio.band) then return end
  local ok = audio.available and audio.available()
  if not ok then
    m.quiet = m.quiet + dt
    if m.quiet > 2 and not m.warned then m.warned = true; print('Musik-Wellen: Windows-Ton nicht lesbar (kein Ausgabegeraet?)') end
    return
  end
  local boost = L.boost or 1
  for n, f in ipairs(MW) do
    local v = math.min(1, bandavg(f.a, f.b) * boost)
    m.cd[n] = m.cd[n] - dt
    -- Schlag = deutlich ueber dem Durchschnitt der letzten Sekunde (Stille und gleichmaessiger Ton loesen nichts aus)
    if m.cd[n] <= 0 and v > 0.12 and v > m.avg[n] * 1.25 + 0.06 then
      m.cd[n] = f.cd
      local amp = math.min(1, 0.45 + (v - m.avg[n]) * 1.5)
      local base = 1.5 * (L.width or 100) / 100 * (n == 1 and 1.6 or 1)
      st.rings[#st.rings + 1] = { front = 0, v = f.v * (L.speed or 20) * 0.5, hw = f.hw or math.max(1.5, base), amp = amp, u = f.u }
      if #st.rings > 16 then table.remove(st.rings, 1) end
    end
    m.avg[n] = m.avg[n] + (v - m.avg[n]) * math.min(1, dt * 1.2)
  end
end

local function advance(i, L, dt)
  local st = state[i]
  if L.fx == 'meter' then
    -- Zustandsanzeige: die Tasten der Ebene (von links nach rechts) fuellen sich wie ein Balken
    if not st.order then
      local list = {}
      for _, k in ipairs(ids) do if inlayer(L, k) then list[#list + 1] = k end end
      table.sort(list, function(a, b)
        if math.abs(pos[a][1] - pos[b][1]) > 0.01 then return pos[a][1] < pos[b][1] end
        return pos[a][2] < pos[b][2]
      end)
      st.order, st.rank, st.val = list, {}, 0
      for r, k in ipairs(list) do st.rank[k] = r - 1 end
    end
    local v = sys and ((L.src == 'volume') and sys.volume() or (L.src ~= 'volume' and sys.cpu())) or nil
    if v then st.val = st.val + (v - st.val) * math.min(1, dt * 6); st.live = true end
    st.t = (st.t or 0) + dt
    if not st.live and st.t > 3 and not st.warned then
      st.warned = true; print('Zustandsanzeige: ' .. ((L.src == 'volume') and 'Lautstaerke' or 'CPU-Last') .. ' nicht lesbar')
    end
  elseif L.fx == 'equalizer' then
    -- Equalizer: jede Tastenspalte ist ein Frequenzband (links tief, rechts hoch); Balkenhoehe = Lautstaerke, Marke faellt langsam
    st.levels, st.peaks = st.levels or {}, st.peaks or {}
    local n = math.floor(W) + 1
    for c = 0, n do
      local v = (audio and audio.band) and audio.band(c / n) or 0
      v = math.max(0, math.min(1, v * (L.boost or 1)))
      st.levels[c] = v
      st.peaks[c] = math.max((st.peaks[c] or 0) - dt * 0.45, v)
    end
  elseif L.fx == 'musicwave' then
    mw_advance(L, st, dt)
  elseif L.fx == 'reactive' then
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
            st.rings[#st.rings + 1] = { x = pos[k][1], y = pos[k][2], r = 0, max = W + 3 + math.max(1.5, L.width / 100 * 2.5) }
          end
        end
      end
    end
    if L.fx == 'event' then event_tick(L, st, dt) end
    advance(i, L, dt)
  end
  pressed = {}
  released = {}
  local function blend(key)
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
    return r, g, b
  end
  for _, key in ipairs(ids) do
    local r, g, b = blend(key)
    leds.set(key, r, g, b)
    if mkeys and (key == mkeys[1] or key == mkeys[2]) then mkeys[key] = { r, g, b } end
  end
  -- Maus zeigt dieselbe Animation: Mausrad = Farbe der Tastaturmitte, Logo = Farbe rechts
  if mouse and mouse.set then
    if mdirect then
      for n = 1, 2 do mouse.set(n, blend(MAUS[n])) end
    elseif not mkeys then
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
