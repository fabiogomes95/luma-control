return {
    name = "Próximas datas", size = {2, 1}, refresh = 900,
    render = function(ctx)
        local t, list = ctx.time, {}
        local today = serial(t.year, t.month, t.day)
        for _, item in ipairs(items) do
            local day = serial(item.y, item.m, item.d)
            if item.yearly then
                day = serial(t.year, item.m, item.d)
                if day < today then day = serial(t.year + 1, item.m, item.d) end
            end
            if day >= today then
                local at = 1
                while list[at] and list[at].day <= day do at = at + 1 end
                table.insert(list, at, {name=item.name, day=day})
            end
        end
        if #list == 0 then return ui.card {ui.text("Nenhuma data marcada", {size=24})} end
        local card = {}
        for i = 1, math.min(3, #list) do
            card[i] = ui.text(list[i].name .. " · " .. wait(list[i].day - today),
                {size=24, color=i == 1 and "#FBBF24" or "white"})
        end
        return ui.card(card)
    end
}
