import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputDirectory
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations
import java.io.File
import javax.inject.Inject

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

val protoc = configurations.create("protoc")

abstract class GenerateProtoTask @Inject constructor(
    private val execOperations: ExecOperations,
) : DefaultTask() {
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val protoDir: DirectoryProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @get:Input
    abstract val protocExecutable: Property<String>

    @TaskAction
    fun generate() {
        val root = protoDir.get().asFile
        val output = outputDir.get().asFile
        output.mkdirs()

        val protos = listOf(
            "r2p/v1/common.proto",
            "r2p/v1/pairing.proto",
            "r2p/v1/session.proto",
            "r2p/v1/input.proto",
            "r2p/v1/gamepad.proto",
            "r2p/v1/media.proto",
            "r2p/v1/control.proto",
        ).map { File(root, it) }

        execOperations.exec {
            executable = protocExecutable.get()
            args("--proto_path=${root.absolutePath}", "--java_out=lite:${output.absolutePath}")
            args(protos.map { it.absolutePath })
        }
    }
}

val generateProto = tasks.register<GenerateProtoTask>("generateProto") {
    protoDir.set(rootProject.layout.projectDirectory.dir("../protocol"))
    outputDir.set(layout.buildDirectory.dir("generated/source/proto/main/java"))
    protocExecutable.set(protoc.elements.map { it.single().asFile.absolutePath })
}

android {
    namespace = "com.gabrielsantoslima.r2p"
    compileSdk = 37

    defaultConfig {
        applicationId = "com.gabrielsantoslima.r2p"
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

androidComponents {
    onVariants { variant ->
        variant.sources.java?.addGeneratedSourceDirectory(generateProto, GenerateProtoTask::outputDir)
    }
}

dependencies {
    protoc("com.google.protobuf:protoc:${libs.versions.protobuf.get()}:windows-x86_64@exe")

    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.protobuf.javalite)

    testImplementation(libs.junit)
    debugImplementation(libs.androidx.compose.ui.tooling)
}
