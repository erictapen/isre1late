-- SPDX-FileCopyrightText: 2023 Kerstin Humm <mail@erictapen.name>
-- SPDX-License-Identifier: GPL-3.0-or-later


module Components.MareyDiagram exposing (view)

import Components.DiagramLines exposing (nowLine, stationLines, timeLines)
import Dict exposing (Dict)
import Html.Attributes as HA exposing (class, id, style)
import List exposing (filterMap, head, indexedMap, map)
import Maybe exposing (withDefault)
import Model exposing (Direction(..), DistanceMatrix, Mode(..), Model, stationPos, stations, trainPos)
import Msg exposing (Msg(..), TouchMsgType(..))
import String exposing (fromFloat, fromInt)
import Svg as S exposing (Svg, g, line, path, svg, text_)
import Svg.Attributes as SA
    exposing
        ( d
        , fill
        , fontSize
        , height
        , preserveAspectRatio
        , stroke
        , strokeWidth
        , viewBox
        , width
        , x
        , x1
        , x2
        , y
        , y1
        , y2
        )
import Svg.Events
import Time exposing (Posix, millisToPosix, posixToMillis)
import Types exposing (DelayRecord, StationId, TripId, decodeDelayEvents, decodeDelayRecord)
import Utils
    exposing
        ( httpErrorToString
        , onTouch
        , percentageStr
        , posixSecToSvg
        , posixToSec
        , posixToSvgQuotient
        , touchCoordinates
        )


tripLines : Mode -> DistanceMatrix -> Direction -> Int -> Dict TripId (List DelayRecord) -> Svg Msg
tripLines mode distanceMatrix selectedDirection historicSeconds delayDict =
    let
        -- An svg d segment for a given directon and delay record
        tripD : Bool -> DelayRecord -> Maybe ( Float, Float )
        tripD secondPass { time, previousStation, nextStation, percentageSegment, delay } =
            case trainPos distanceMatrix previousStation nextStation percentageSegment of
                Just ( yPos, direction, skipsLines ) ->
                    if direction == selectedDirection then
                        Just
                            ( posixSecToSvg <|
                                posixToSec time
                                    + (if secondPass then
                                        -- Apparently this is never < 0 anyway?
                                        max 0 delay

                                       else
                                        0
                                      )
                            , 100 * yPos
                            )

                    else
                        Nothing

                _ ->
                    Nothing

        -- Consecutive points of a trip where it is cancelled
        cancelledRuns : List DelayRecord -> List (List ( Float, Float ))
        cancelledRuns delayRecords =
            let
                step dr ( current, runs ) =
                    case ( dr.cancelled, tripD False dr ) of
                        ( True, Just point ) ->
                            ( point :: current, runs )

                        _ ->
                            ( [], closeRun current runs )

                closeRun current runs =
                    if List.length current > 1 then
                        List.reverse current :: runs

                    else
                        runs

                ( last, done ) =
                    List.foldl step ( [], [] ) delayRecords
            in
            closeRun last done

        cancelledPath : List ( Float, Float ) -> Svg Msg
        cancelledPath points =
            path
                [ stroke "hsl(0, 0%, 40%)"
                , fill "none"
                , strokeWidth "4px"
                , SA.strokeDasharray "6 4"
                , HA.attribute "vector-effect" "non-scaling-stroke"
                , d <|
                    "M"
                        ++ (String.join " L" <|
                                map (\( x, y ) -> fromFloat x ++ "," ++ fromFloat y) points
                           )
                ]
                []

        tripLabel : List DelayRecord -> String
        tripLabel delayRecords =
            let
                trainNumber =
                    withDefault "" <|
                        List.head <|
                            filterMap .trainNumber delayRecords

                maxDelay =
                    withDefault 0 <|
                        List.maximum <|
                            map .delay delayRecords

                status =
                    if not (List.isEmpty delayRecords) && List.all .cancelled delayRecords then
                        "cancelled"

                    else if maxDelay >= 60 then
                        "up to +" ++ fromInt (maxDelay // 60) ++ " min"

                    else
                        "on time"
            in
            String.join " · " <|
                [ "RE1 " ++ trainNumber, status ]
                    ++ (if List.any .cancelled delayRecords && status /= "cancelled" then
                            [ "partly cancelled" ]

                        else
                            []
                       )

        tripLine : ( TripId, List DelayRecord ) -> Svg Msg
        tripLine ( tripId, delayRecords ) =
            let
                intendedPath =
                    "M"
                        ++ (String.join " L" <|
                                map
                                    (Tuple.mapBoth
                                        fromFloat
                                        fromFloat
                                        >> (\( x, y ) -> x ++ "," ++ y)
                                    )
                                <|
                                    filterMap identity <|
                                        map (tripD False) delayRecords
                           )
            in
            g
                [ SA.id tripId
                ]
                ([ S.title []
                    [ S.text (tripLabel delayRecords) ]

                 -- The red area for delay
                 , path
                    [ stroke "none"

                    -- red for delay
                    , fill "hsl(0, 72%, 67%)"
                    , d <|
                        "M"
                            ++ (String.join " L" <|
                                    map
                                        (\( x, y ) -> fromFloat x ++ "," ++ fromFloat y)
                                    <|
                                        filterMap identity <|
                                            List.concat
                                                [ map (tripD False) delayRecords
                                                , map (tripD True) <| List.reverse delayRecords
                                                ]
                               )
                    ]
                    []

                 -- black stroke for the intended time
                 , path
                    [ SA.class "trip-line"
                    , stroke "black"
                    , fill "none"
                    , strokeWidth "1px"
                    , HA.attribute "vector-effect" "non-scaling-stroke"
                    , d intendedPath
                    ]
                    []

                 -- invisible stroke for clickable area
                 ]
                    ++ map cancelledPath (cancelledRuns delayRecords)
                    ++ [ path
                            [ stroke "black"
                            , SA.strokeOpacity "0"
                            , SA.pointerEvents "stroke"
                            , fill "none"
                            , strokeWidth
                                (if mode == Hour then
                                    "30px"

                                 else
                                    "16px"
                                )
                            , HA.attribute "vector-effect" "non-scaling-stroke"
                            , d intendedPath
                            ]
                            []
                       ]
                )
    in
    g [ id "trip-paths" ] <| map tripLine <| Dict.toList delayDict


view : Model -> Posix -> Int -> Time.Zone -> List (Svg Msg)
view model now hisSeconds timeZone =
    [ nowLine model.mode now
    , timeLines model.mode hisSeconds timeZone now
    , g [ SA.id "station-lines" ] <|
        stationLines
            hisSeconds
            now
            model.distanceMatrix
    , tripLines
        model.mode
        model.distanceMatrix
        model.direction
        hisSeconds
        model.delayRecords
    ]
