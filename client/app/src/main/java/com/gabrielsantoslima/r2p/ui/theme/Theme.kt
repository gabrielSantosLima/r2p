package com.gabrielsantoslima.r2p.ui.theme

import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

private val NorteColorScheme = darkColorScheme(
    primary = NorteColors.Accent,
    onPrimary = NorteColors.AccentContrast,
    primaryContainer = NorteColors.Accent.copy(alpha = 0.16f),
    onPrimaryContainer = NorteColors.Text,
    secondary = NorteColors.Info,
    onSecondary = NorteColors.AccentContrast,
    background = NorteColors.Bg,
    onBackground = NorteColors.Text,
    surface = NorteColors.Surface,
    onSurface = NorteColors.Text,
    surfaceVariant = NorteColors.SurfaceRaised,
    onSurfaceVariant = NorteColors.TextMuted,
    outline = NorteColors.BorderStrong,
    error = NorteColors.Danger,
    onError = NorteColors.AccentContrast,
)

private val NorteTypography = Typography(
    headlineLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 28.sp,
        lineHeight = 34.sp,
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 20.sp,
        lineHeight = 26.sp,
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 18.sp,
        lineHeight = 24.sp,
    ),
    bodyLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 15.sp,
        lineHeight = 22.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 13.sp,
        lineHeight = 19.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 14.sp,
        lineHeight = 20.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 11.sp,
        lineHeight = 14.sp,
        letterSpacing = 0.6.sp,
    ),
)

private val NorteShapes = Shapes(
    extraSmall = RoundedCornerShape(NorteRadius.Sm),
    // Material3 morphs pressed buttons to Shapes.small; keep it round like the button shape.
    small = CircleShape,
    medium = RoundedCornerShape(NorteRadius.Md),
    large = RoundedCornerShape(NorteRadius.Lg),
    extraLarge = RoundedCornerShape(NorteRadius.Lg),
)

@Composable
fun R2pTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = NorteColorScheme,
        typography = NorteTypography,
        shapes = NorteShapes,
        content = content,
    )
}
