-- SPDX-FileCopyrightText: 2023 Kerstin Humm <mail@erictapen.name>
-- SPDX-License-Identifier: GPL-3.0-or-later


module Week.View exposing (view)

import Components.DiagramLines exposing (stationLines)
import Dict
import Html exposing (Html, div)
import List exposing (map)
import Model exposing (DelayEventsMatrix, DistanceMatrix, HeatMapTile)
import Msg exposing (Msg(..))
import String exposing (fromFloat, fromInt)
import Svg as S exposing (Svg, g, rect)
import Svg.Attributes as SA exposing (fill, height, stroke, width, x, y)
import Time exposing (Posix)
import Utils exposing (posixSecToSvg, posixToSec, posixToSvgQuotient)
import Week.Constants


maxDelayPerSecondPerTile =
    -- TODO make this dependent on tile size
    1500000


colorValue i =
    let
        lightness =
            max 0 <| min 100 <| round <| 50 + 50 * (1 - (toFloat i / maxDelayPerSecondPerTile))
    in
    "hsl(0, 100%, " ++ fromInt lightness ++ "%)"


cancelledColorValue : Float -> String
cancelledColorValue share =
    "hsl(0, 0%, " ++ fromInt (round (80 - 55 * share)) ++ "%)"


heatMapTile : Posix -> ( ( Int, Int ), HeatMapTile ) -> Svg Msg
heatMapTile now ( ( column, row ), tile ) =
    let
        cancelledShare =
            toFloat tile.cancelledSeconds / toFloat (max 1 tile.seconds)
    in
    rect
        [ x <| fromFloat <| posixSecToSvg <| posixToSec now - (column + 1) * Week.Constants.secondsPerColumn
        , y <| fromFloat <| (*) 100 <| toFloat row / toFloat Week.Constants.rows
        , width <| fromFloat <| toFloat Week.Constants.secondsPerColumn / posixToSvgQuotient
        , height <| fromFloat <| (*) 100 <| 1 / toFloat Week.Constants.rows
        , stroke "none"
        , fill <|
            if tile.cancelledSeconds > 0 then
                cancelledColorValue cancelledShare

            else
                colorValue tile.delay
        ]
        [ S.title []
            [ S.text <|
                "avg. delay: "
                    ++ fromInt (round (toFloat tile.delay / toFloat (max 1 tile.seconds) / 60))
                    ++ " min"
                    ++ (if tile.cancelledSeconds > 0 then
                            ", cancelled: " ++ fromInt (round (100 * cancelledShare)) ++ "%"

                        else
                            ""
                       )
            ]
        ]


view : Int -> DistanceMatrix -> Posix -> Maybe DelayEventsMatrix -> List (Svg Msg)
view hisSeconds distanceMatrix now mM =
    case mM of
        Just m ->
            (map (heatMapTile now) <| Dict.toList m)
                ++ stationLines
                    hisSeconds
                    now
                    distanceMatrix

        Nothing ->
            []
