local function serial(y, m, d)
    if m <= 2 then y = y - 1; m = m + 12 end
    return 365*y + y//4 - y//100 + y//400 + (153*(m - 3) + 2)//5 + d
end
local function wait(n)
    if n <= 0 then return "hoje" elseif n == 1 then return "amanhã" end
    return "em " .. n .. " dias"
end
