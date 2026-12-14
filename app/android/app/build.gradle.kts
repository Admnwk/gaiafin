plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "io.github.admnwk.gaiafin"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "io.github.admnwk.gaiafin"
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        // A versao vem do pubspec.yaml.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    buildTypes {
        release {
            // Ainda sem chave propria: o pacote de teste sai assinado com a chave de depuracao. A assinatura de
            // verdade entra junto com a primeira versao publicada.
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

dependencies {
    // O pedido de biometria do sistema, para abrir o aplicativo com a digital ou o rosto.
    implementation("androidx.biometric:biometric:1.1.0")
}
