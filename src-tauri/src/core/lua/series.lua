local months = {"jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"}
return {
    name = "Próximos episódios", size = {2, 1}, refresh = 21600,
    render = function(ctx)
        local t = ctx.time
        local today = serial(t.year, t.month, t.day)
        local function status(key)
            local show = type(ctx.feeds) == "table" and ctx.feeds[key]
            if type(show) ~= "table" then return "…" end
            local embedded = type(show._embedded) == "table" and show._embedded
            local episode = embedded and type(embedded.nextepisode) == "table" and embedded.nextepisode
            local date = episode and type(episode.airdate) == "string" and episode.airdate or ""
            local y, m, d = tonumber(string.sub(date, 1, 4)), tonumber(string.sub(date, 6, 7)), tonumber(string.sub(date, 9, 10))
            local day = y and m and d and serial(y, m, d)
            if not day or day < today then return show.status == "Ended" and "fim" or "sem data" end
            if day - today <= 1 then return wait(day - today) end
            return string.format("%d %s", d, months[m])
        end
        local card = {}
        for i, item in ipairs(items) do
            card[i] = ui.row {
                top = (i - 1) * 44, gap = 0,
                ui.text(status(item.key), {size=28, weight=500, tracking=0, opacity=0.6, width=124}),
                ui.text(item.name, {size=28, weight=500, tracking=0})
            }
        end
        if #card == 0 then card[1] = ui.text("Nenhuma série escolhida") end
        return ui.card(card)
    end
}
