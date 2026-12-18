-- Deutschland-Flagge: Schwarz-Rot-Gold, ruhig stehend.
-- Klick-Animation: Die gedrückte Taste leuchtet weiß, die Tasten direkt drumherum glimmen kurz mit und verblassen.
-- Maus: Mausrad = rot, Logo = gold; beim Tippen blitzen beide kurz auf.
local SCHWARZ, ROT, GOLD = { 1, 1, 1 }, { 255, 0, 0 }, { 255, 170, 0 }  -- Schwarz = praktisch aus (1,1,1)
local RADIUS, DAUER = 1.9, 0.45     -- wie weit das Glimmen reicht (Tasten) / wie lange es dauert (s)
local glows, flash = {}, 0

local function band(y, h)           -- oberes Drittel schwarz, mittleres rot, unteres gold
  local f = y / h
  if f < 0.34 then return SCHWARZ elseif f < 0.67 then return ROT end
  return GOLD
end

function on_key_down(key)
  local x, y = leds.pos(key)
  glows[#glows + 1] = { x = x, y = y, t = 0 }
  flash = 1
end

function on_tick(dt)
  flash = math.max(0, flash - dt * 3)
  for i = #glows, 1, -1 do
    glows[i].t = glows[i].t + dt
    if glows[i].t > DAUER then table.remove(glows, i) end
  end

  local w, h = leds.size()
  for _, key in ipairs(leds.keys()) do
    local x, y = leds.pos(key)
    local c = band(y, h)
    local r, g, b = c[1], c[2], c[3]
    for _, gl in ipairs(glows) do
      local d = math.sqrt((x - gl.x) ^ 2 + (y - gl.y) ^ 2)
      local k = math.max(0, 1 - d / RADIUS) * (1 - gl.t / DAUER)       -- nah dran = stark, weiter weg = schwach
      r, g, b = r + (255 - r) * k, g + (255 - g) * k, b + (255 - b) * k -- Richtung Weiß
    end
    if keyboard.is_down(key) then r, g, b = 255, 255, 255 end
    leds.set(key, r, g, b)
  end

  mouse.set(1, 255, 255 * flash, 255 * flash)
  mouse.set(2, 255, 170 + 85 * flash, 255 * flash)
end
