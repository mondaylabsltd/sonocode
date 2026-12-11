package com.shelchin.sonocode.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** Line icons, as vectors. */
object Icons {
    private fun icon(name: String, stroke: Float, vararg paths: String, filled: List<String> = emptyList()) =
        ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).apply {
            for (p in paths) addPath(
                pathData = addPathNodes(p),
                stroke = SolidColor(Color.Black),
                strokeLineWidth = stroke,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            )
            for (p in filled) addPath(pathData = addPathNodes(p), fill = SolidColor(Color.Black))
        }.build()

    val chevronLeft = icon("back", 2.2f, "m14.5 6-6 6 6 6")
    val upload = icon("upload", 1.8f, "M12 15V4M7.5 8.5 12 4l4.5 4.5", "M4 14v3.5A2.5 2.5 0 0 0 6.5 20h11a2.5 2.5 0 0 0 2.5-2.5V14")
    val pause = icon("pause", 0f, filled = listOf("M7 5h2a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z", "M15 5h2a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1h-2a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z"))
    val play = icon("play", 0f, filled = listOf("M7 5.5v13a1 1 0 0 0 1.5.86l11-6.5a1 1 0 0 0 0-1.72l-11-6.5A1 1 0 0 0 7 5.5Z"))
    val close = icon("close", 1.8f, "M6 6l12 12M18 6 6 18")
    val check = icon("check", 2.2f, "m5 12.5 4.5 4.5L19 7.5")
    val mic = icon("mic", 1.8f, "M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3Z", "M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")
    val wave = icon("wave", 2f, "M4 10v4M8 7v10M12 4v16M16 8v8M20 10v4")
    val photo = icon("photo", 1.8f, "M5.5 4h13A2.5 2.5 0 0 1 21 6.5v11a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5v-11A2.5 2.5 0 0 1 5.5 4Z", "m3.5 16 5-5 4 4 2.5-2.5 5.5 5.5", "M15.5 8.5h.01")
    val wrap = icon("wrap", 1.9f, "M4 6h16M4 12h13a3 3 0 0 1 0 6h-4", "m15 16-2 2 2 2M4 18h5")
}
