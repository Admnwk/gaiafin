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
        // So' as ABIs pedidas no `flutter build --target-platform`: o plugin do Flutter poe as 3 dele, e os plugins
        // com biblioteca nativa (camera, jni) entram com armeabi-v7a e x86_64 num APK que so' tem o Flutter de
        // arm64. Um aparelho 32 bits instalaria e fecharia ao abrir. Sem a propriedade, fica o padrao do Flutter.
        val pedidas = (project.findProperty("target-platform") as String?)
            ?.split(',')
            ?.mapNotNull {
                mapOf("android-arm" to "armeabi-v7a", "android-arm64" to "arm64-v8a", "android-x64" to "x86_64")[it.trim()]
            }
            .orEmpty()
        if (pedidas.isNotEmpty()) {
            ndk {
                abiFilters.clear()
                abiFilters.addAll(pedidas)
            }
        }
    }

    // A chave do projeto vem do ambiente (o fluxo de release a monta a partir dos segredos do repositorio). Sem ela,
    // o pacote local sai com a chave de depuracao: serve para testar, nao para atualizar um app instalado da release.
    val chave = System.getenv("GAIAFIN_ANDROID_KEYSTORE")?.takeIf { it.isNotEmpty() }
    signingConfigs {
        if (chave != null) {
            create("projeto") {
                val senha = System.getenv("GAIAFIN_ANDROID_KEYSTORE_SENHA")
                    ?: error("GAIAFIN_ANDROID_KEYSTORE sem GAIAFIN_ANDROID_KEYSTORE_SENHA")
                storeFile = file(chave)
                storeType = "PKCS12"
                storePassword = senha
                keyAlias = "gaiafin"
                keyPassword = senha
            }
        }
    }

    testOptions {
        // o Robolectric le os recursos do aplicativo
        unitTests.isIncludeAndroidResources = true
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.getByName(if (chave != null) "projeto" else "debug")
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
    testImplementation("junit:junit:4.13.2")
    // as classes do Android nos testes de unidade, sem emulador
    testImplementation("org.robolectric:robolectric:4.18.1")
}
