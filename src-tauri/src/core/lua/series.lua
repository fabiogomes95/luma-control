return {
    name = "Próximos episódios", size = {2, 1}, refresh = 21600,
    render = function(ctx)
        local t = ctx.time
        local today = serial(t.year, t.month, t.day)
        local function status(key)
            local show = type(ctx.feeds) == "table" and ctx.feeds[key]
            if type(show) ~= "table" then return "aguardando dados" end
            local embedded = type(show._embedded) == "table" and show._embedded
            local episode = embedded and type(embedded.nextepisode) == "table" and embedded.nextepisode
            local date = episode and type(episode.airdate) == "string" and episode.airdate or ""
            local y, m, d = tonumber(string.sub(date, 1, 4)), tonumber(string.sub(date, 6, 7)), tonumber(string.sub(date, 9, 10))
            local day = y and m and d and serial(y, m, d)
            if not day or day < today then return show.status == "Ended" and "encerrada" or "sem data" end
            local label = ""
            if episode.number == 1 and type(episode.season) == "number" then
                label = episode.season == 1 and "estreia " or string.format("temporada %d ", episode.season)
            elseif type(episode.number) == "number" then
                label = string.format("ep. %d ", episode.number)
            end
            return label .. wait(day - today)
        end
        local card = {}
        for i, item in ipairs(items) do card[i] = ui.text(item.name .. " · " .. status(item.key)) end
        if #card == 0 then card[1] = ui.text("Nenhuma série escolhida") end
        return ui.card(card)
    end
}
