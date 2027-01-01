// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#ifndef RUNNER_JANELA_H_
#define RUNNER_JANELA_H_

#include <flutter/binary_messenger.h>
#include <flutter/encodable_value.h>
#include <flutter/method_channel.h>
#include <windows.h>

#include <memory>
#include <string>
#include <vector>

class AlvoDeArquivos;

// O que o aplicativo pede a' janela do Windows, pelo canal `gaiafin/janela` (o outro lado e' `lib/janela.dart`):
//
//   proteger(bool)                   a foto da tela e o compartilhamento veem a janela preta
//   barra({escura, fundo, texto})    a barra de titulo nas cores do tema do aplicativo
//   posicao() -> [e, t, d, b, max]   o lugar da janela quando nao esta' maximizada, e se esta'
//   posicionar([e, t, d, b, max])    volta ao lugar; `false` se ele ja' nao fica em tela nenhuma
//   aceitarArquivos(bool)            soltar um arquivo na janela vale ou nao
//
// E o que a janela conta: arquivo.sobre(quantos), arquivo.saiu(), arquivo.solto([caminhos]).
class Janela {
 public:
  // |janela| e' a de fora; |vista|, a do Flutter dentro dela (e' sobre ela que o arquivo passa).
  Janela(HWND janela, HWND vista, flutter::BinaryMessenger* mensageiro);
  ~Janela();

  Janela(const Janela&) = delete;
  Janela& operator=(const Janela&) = delete;

  // Como a janela aparece na primeira vez: normal ou maximizada.
  int ComoMostrar() const { return como_mostrar_; }

  // O aplicativo ja' pintou a barra: a cor do sistema nao vale mais.
  bool PintouABarra() const { return pintou_a_barra_; }

  // Menor que isto os botoes nao cabem.
  static void LimitarTamanho(HWND janela, MINMAXINFO* limites);

 private:
  void Atender(const flutter::MethodCall<flutter::EncodableValue>& chamada,
               std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>>
                   resposta);
  bool Proteger(bool proteger);
  void Pintar(const flutter::EncodableMap& cores);
  flutter::EncodableValue Posicao() const;
  bool Posicionar(const flutter::EncodableList& lugar);

  HWND janela_;
  HWND vista_;
  int como_mostrar_ = SW_SHOWNORMAL;
  bool pintou_a_barra_ = false;
  std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>> canal_;
  AlvoDeArquivos* alvo_ = nullptr;
};

#endif  // RUNNER_JANELA_H_
