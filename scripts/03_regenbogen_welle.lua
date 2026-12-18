-- Regenbogen-Welle über Tastatur und Maus.
local t = 0

function on_tick(dt)
  t = t + dt * 0.25
  local w, h = leds.size()
  for _, key in ipairs(leds.keys()) do
    local x, y = leds.pos(key)
    leds.set(key, color.hsv(t + x / w + (y / h) * 0.15, 1, 1))
  end
  mouse.set(1, color.hsv(t, 1, 1))        -- 1 = Mausrad
  mouse.set(2, color.hsv(t + 0.5, 1, 1))  -- 2 = Logo
end
