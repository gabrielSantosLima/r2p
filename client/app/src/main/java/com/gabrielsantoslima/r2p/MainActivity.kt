package com.gabrielsantoslima.r2p

import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.lifecycle.viewmodel.compose.viewModel
import com.gabrielsantoslima.r2p.ui.ClientViewModel
import com.gabrielsantoslima.r2p.ui.R2pApp
import com.gabrielsantoslima.r2p.ui.theme.R2pTheme
import com.gabrielsantoslima.r2p.util.AppLog

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
        )
        AppLog.info("app_start", "version" to BuildConfig.VERSION_NAME)
        setContent {
            val viewModel: ClientViewModel = viewModel(
                factory = ClientViewModel.factory(applicationContext),
            )
            R2pTheme {
                R2pApp(viewModel)
            }
        }
    }
}
