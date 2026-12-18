-- Deutschland-Flagge: Schwarz-Rot-Gold, die leicht im Wind weht.
-- Klick-Animation: Jeder Tastendruck schickt einen weißen Leuchtring über die Fahne, die gedrückte Taste blitzt weiß.
-- Maus: Mausrad = rot, Logo = gold; beim Tippen blitzen beide kurz auf.
local SCHWARZ, ROT, GOLD = { 22, 22, 26 }, { 255, 0, 0 }, { 255, 170, 0 }
local DAUER, SPEED = 1.0, 16        -- Lebensdauer des Rings (s), Ausbreitung (Tasten/s)
local waves, t, flash = {}, 0, 0

local function band(y, h)           -- oberes Drittel schwarz, mittleres rot, unteres gold
  local f = y / h
  if f < 0.34 then return SCHWARZ elseif f < 0.67 then return ROT end
  return GOLD
end

function on_key_down(key)
  local x, y = leds.pos(key)
  waves[#waves + 1] = { x = x, y = y, t = 0 }
  flash = 1
end

function on_tick(dt)
  t = t + dt
  flash = math.max(0, flash - dt * 3)
  for i = #waves, 1, -1 do
    waves[i].t = waves[i].t + dt
    if waves[i].t > DAUER then table.remove(waves, i) end
  end

  local w, h = leds.size()
  for _, key in ipairs(leds.keys()) do
    local x, y = leds.pos(key)
    local c = band(y, h)
    local wind = 0.8 + 0.2 * math.sin(x * 0.55 - t * 3 + y * 0.4)   -- weht von links nach rechts
    local r, g, b = c[1] * wind, c[2] * wind, c[3] * wind
    for _, wv in ipairs(waves) do
      local d = math.sqrt((x - wv.x) ^ 2 + (y - wv.y) ^ 2)
      local k = math.max(0, 1 - math.abs(d - wv.t * SPEED) / 1.4) * (1 - wv.t / DAUER)
      r, g, b = r + (255 - r) * k, g + (255 - g) * k, b + (255 - b) * k   -- Richtung Weiß
    end
    if keyboard.is_down(key) then r, g, b = 255, 255, 255 end
    leds.set(key, r, g, b)
  end

  local pulse = 0.75 + 0.25 * math.sin(t * 3)
  mouse.set(1, 255 * pulse + (255 - 255 * pulse) * flash, 255 * flash, 255 * flash)
  mouse.set(2, 255 * pulse + (255 - 255 * pulse) * flash, 170 * pulse + (255 - 170 * pulse) * flash, 255 * flash)
end
