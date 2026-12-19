package com.gabrielsantoslima.r2p.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gabrielsantoslima.r2p.ui.theme.NorteColors
import com.gabrielsantoslima.r2p.ui.theme.NorteRadius
import kotlin.math.abs
import kotlin.math.sqrt

private data class MarkDot(val x: Float, val y: Float, val radius: Float)

private val markDots: List<MarkDot> = run {
    val spacing = 10.4f
    val centers = buildList {
        for (q in -2..2) {
            for (r in -2..2) {
                if (abs(q + r) > 2) continue
                val x = 32f + spacing * (q + r / 2f)
                val y = 32f + spacing * r * sqrt(3f) / 2f
                add(x to y)
            }
        }
    }
    val minX = centers.minOf { it.first }
    val maxX = centers.maxOf { it.first }
    centers.map { (x, y) ->
        val t = (x - minX) / (maxX - minX)
        MarkDot(x = x, y = y, radius = 1.9f + 2.2f * t)
    }
}

/** Vector rendering of the r2p halftone globe tile. */
@Composable
fun BrandMark(size: Dp, modifier: Modifier = Modifier) {
    Canvas(modifier = modifier.size(size)) {
        val scale = this.size.width / 64f
        drawRoundRect(
            color = NorteColors.Accent,
            cornerRadius = CornerRadius(14f * scale, 14f * scale),
        )
        for (dot in markDots) {
            drawCircle(
                color = NorteColors.AccentContrast,
                radius = dot.radius * scale,
                center = Offset(dot.x * scale, dot.y * scale),
            )
        }
    }
}

@Composable
fun StageBadge(text: String, color: Color, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(NorteRadius.Pill)
    Box(
        modifier = modifier
            .clip(shape)
            .background(color.copy(alpha = 0.14f))
            .border(1.dp, color, shape)
            .padding(horizontal = 10.dp, vertical = 5.dp),
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            color = color,
        )
    }
}
