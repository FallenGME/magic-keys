-- Klick-Welle: Bei jedem Tastendruck läuft ein farbiger Ring von der Taste aus über die Tastatur.
-- Funktionen: leds.set(taste, r,g,b) | leds.pos(taste) -> x,y | leds.keys() | color.hsv(h,s,v) -> r,g,b
local waves = {}
local DAUER, SPEED = 1.2, 14        -- Sekunden Lebensdauer, Tasten pro Sekunde

function on_key_down(key)
  local x, y = leds.pos(key)
  waves[#waves + 1] = { x = x, y = y, t = 0, hue = math.random() }
end

function on_tick(dt)
  for i = #waves, 1, -1 do
    waves[i].t = waves[i].t + dt
    if waves[i].t > DAUER then table.remove(waves, i) end
  end
  for _, key in ipairs(leds.keys()) do
    local x, y = leds.pos(key)
    local r, g, b = 0, 0, 0
    for _, w in ipairs(waves) do
      local d = math.sqrt((x - w.x) ^ 2 + (y - w.y) ^ 2)
      local k = math.max(0, 1 - math.abs(d - w.t * SPEED) / 1.6) * (1 - w.t / DAUER)
      if k > 0 then
        local cr, cg, cb = color.hsv(w.hue, 1, k)
        r, g, b = math.max(r, cr), math.max(g, cg), math.max(b, cb)
      end
    end
    leds.set(key, r, g, b)
  end
end
