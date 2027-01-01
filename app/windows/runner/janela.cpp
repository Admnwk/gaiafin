// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "janela.h"

#include <dwmapi.h>
#include <flutter/standard_method_codec.h>
#include <flutter_windows.h>
#include <ole2.h>
#include <shellapi.h>

#include <functional>
#include <utility>

#include "utils.h"

// O SDK do Windows mais antigo nao conhece as cores da barra (Windows 11); o sistema que nao as tem recusa, e fica a dele.
#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef DWMWA_CAPTION_COLOR
#define DWMWA_CAPTION_COLOR 35
#endif
#ifndef DWMWA_TEXT_COLOR
#define DWMWA_TEXT_COLOR 36
#endif

namespace {

using flutter::EncodableList;
using flutter::EncodableMap;
using flutter::EncodableValue;

constexpr int kLarguraMinima = 360;
constexpr int kAlturaMinima = 520;

// O inteiro de |valor|, que o canal manda em 32 ou 64 bits conforme o tamanho.
bool LerInteiro(const EncodableValue& valor, LONG* saida) {
  if (const auto* curto = std::get_if<int32_t>(&valor)) {
    *saida = *curto;
    return true;
  }
  if (const auto* longo = std::get_if<int64_t>(&valor)) {
    if (*longo < LONG_MIN || *longo > LONG_MAX) return false;
    *saida = static_cast<LONG>(*longo);
    return true;
  }
  return false;
}

// 0xRRGGBB do aplicativo para a ordem do Windows.
COLORREF Cor(LONG rgb) {
  return RGB((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);
}

// Os caminhos dos arquivos que |dados| traz; vazio se ele traz outra coisa.
std::vector<std::string> Caminhos(IDataObject* dados) {
  std::vector<std::string> caminhos;
  FORMATETC formato = {CF_HDROP, nullptr, DVASPECT_CONTENT, -1, TYMED_HGLOBAL};
  STGMEDIUM meio = {};
  if (dados == nullptr || FAILED(dados->GetData(&formato, &meio))) {
    return caminhos;
  }
  HDROP soltos = static_cast<HDROP>(meio.hGlobal);
  const UINT quantos = DragQueryFileW(soltos, 0xFFFFFFFF, nullptr, 0);
  for (UINT i = 0; i < quantos; i++) {
    std::wstring caminho(DragQueryFileW(soltos, i, nullptr, 0) + 1, L'\0');
    DragQueryFileW(soltos, i, caminho.data(),
                   static_cast<UINT>(caminho.size()));
    caminhos.push_back(Utf8FromUtf16(caminho.c_str()));
  }
  ReleaseStgMedium(&meio);
  return caminhos;
}

}  // namespace

// Recebe o arquivo arrastado do Explorador.
class AlvoDeArquivos : public IDropTarget {
 public:
  using Contar =
      std::function<void(const std::string&, std::unique_ptr<EncodableValue>)>;

  explicit AlvoDeArquivos(Contar contar) : contar_(std::move(contar)) {}

  void Aceitar(bool aceita) { aceita_ = aceita; }

  // A janela vai fechar: nada mais se conta a ela, mesmo que o sistema ainda segure este objeto.
  void Largar() { contar_ = nullptr; }

  IFACEMETHODIMP QueryInterface(REFIID id, void** saida) override {
    if (saida == nullptr) return E_POINTER;
    if (id == IID_IUnknown || id == IID_IDropTarget) {
      *saida = static_cast<IDropTarget*>(this);
      AddRef();
      return S_OK;
    }
    *saida = nullptr;
    return E_NOINTERFACE;
  }
  IFACEMETHODIMP_(ULONG) AddRef() override {
    return InterlockedIncrement(&referencias_);
  }
  IFACEMETHODIMP_(ULONG) Release() override {
    const ULONG restam = InterlockedDecrement(&referencias_);
    if (restam == 0) delete this;
    return restam;
  }

  IFACEMETHODIMP DragEnter(IDataObject* dados, DWORD, POINTL,
                           DWORD* efeito) override {
    quantos_ = aceita_ ? static_cast<int>(Caminhos(dados).size()) : 0;
    *efeito = Efeito(*efeito);
    if (quantos_ > 0) {
      Dizer("arquivo.sobre", EncodableValue(quantos_));
    }
    return S_OK;
  }
  IFACEMETHODIMP DragOver(DWORD, POINTL, DWORD* efeito) override {
    *efeito = Efeito(*efeito);
    return S_OK;
  }
  IFACEMETHODIMP DragLeave() override {
    if (quantos_ > 0) Dizer("arquivo.saiu", EncodableValue());
    quantos_ = 0;
    return S_OK;
  }
  IFACEMETHODIMP Drop(IDataObject* dados, DWORD, POINTL,
                      DWORD* efeito) override {
    *efeito = Efeito(*efeito);
    if (quantos_ > 0) {
      // o aplicativo pode ter trancado com o arquivo ainda no ar
      if (*efeito == DROPEFFECT_NONE) {
        Dizer("arquivo.saiu", EncodableValue());
      } else {
        EncodableList lista;
        for (auto& caminho : Caminhos(dados)) {
          lista.push_back(EncodableValue(std::move(caminho)));
        }
        Dizer("arquivo.solto", EncodableValue(std::move(lista)));
      }
    }
    quantos_ = 0;
    return S_OK;
  }

 private:
  virtual ~AlvoDeArquivos() = default;

  // So' copia: o aplicativo le o arquivo, nunca o tira do lugar.
  DWORD Efeito(DWORD oferecidos) const {
    return aceita_ && quantos_ > 0 ? (oferecidos & DROPEFFECT_COPY)
                                   : DROPEFFECT_NONE;
  }

  void Dizer(const std::string& nome, EncodableValue valor) {
    if (contar_) contar_(nome, std::make_unique<EncodableValue>(std::move(valor)));
  }

  LONG referencias_ = 1;
  Contar contar_;
  bool aceita_ = false;
  int quantos_ = 0;
};

Janela::Janela(HWND janela, HWND vista, flutter::BinaryMessenger* mensageiro)
    : janela_(janela), vista_(vista) {
  // antes de a janela aparecer: quem escolheu nao proteger tira depois, e nunca ha' um instante a' mostra
  Proteger(true);
  canal_ = std::make_unique<flutter::MethodChannel<EncodableValue>>(
      mensageiro, "gaiafin/janela",
      &flutter::StandardMethodCodec::GetInstance());
  canal_->SetMethodCallHandler(
      [this](const auto& chamada, auto resposta) {
        Atender(chamada, std::move(resposta));
      });
  alvo_ = new AlvoDeArquivos(
      [this](const std::string& nome, std::unique_ptr<EncodableValue> valor) {
        canal_->InvokeMethod(nome, std::move(valor));
      });
  // sem o registro a janela so' nao aceita arquivo solto: o botao de escolher continua la'
  RegisterDragDrop(vista_, alvo_);
}

Janela::~Janela() {
  RevokeDragDrop(vista_);
  alvo_->Largar();
  alvo_->Release();
  canal_->SetMethodCallHandler(nullptr);
}

// static
void Janela::LimitarTamanho(HWND janela, MINMAXINFO* limites) {
  const double escala = FlutterDesktopGetDpiForHWND(janela) / 96.0;
  limites->ptMinTrackSize.x = static_cast<LONG>(kLarguraMinima * escala);
  limites->ptMinTrackSize.y = static_cast<LONG>(kAlturaMinima * escala);
}

void Janela::Atender(
    const flutter::MethodCall<EncodableValue>& chamada,
    std::unique_ptr<flutter::MethodResult<EncodableValue>> resposta) {
  const std::string& nome = chamada.method_name();
  const EncodableValue* valor = chamada.arguments();
  if (nome == "posicao") return resposta->Success(Posicao());
  if (nome == "proteger" || nome == "aceitarArquivos") {
    const bool* ligado = valor ? std::get_if<bool>(valor) : nullptr;
    if (ligado == nullptr) return resposta->Error("janela.pedido");
    if (nome == "proteger") {
      return resposta->Success(EncodableValue(Proteger(*ligado)));
    }
    alvo_->Aceitar(*ligado);
    return resposta->Success();
  }
  if (nome == "barra") {
    const auto* cores = valor ? std::get_if<EncodableMap>(valor) : nullptr;
    if (cores == nullptr) return resposta->Error("janela.pedido");
    Pintar(*cores);
    return resposta->Success();
  }
  if (nome == "posicionar") {
    const auto* lugar = valor ? std::get_if<EncodableList>(valor) : nullptr;
    if (lugar == nullptr) return resposta->Error("janela.pedido");
    return resposta->Success(EncodableValue(Posicionar(*lugar)));
  }
  resposta->NotImplemented();
}

bool Janela::Proteger(bool proteger) {
  return SetWindowDisplayAffinity(janela_,
                                  proteger ? WDA_MONITOR : WDA_NONE) != FALSE;
}

void Janela::Pintar(const EncodableMap& cores) {
  pintou_a_barra_ = true;
  const auto escura = cores.find(EncodableValue("escura"));
  if (escura != cores.end()) {
    if (const bool* sim = std::get_if<bool>(&escura->second)) {
      const BOOL valor = *sim ? TRUE : FALSE;
      DwmSetWindowAttribute(janela_, DWMWA_USE_IMMERSIVE_DARK_MODE, &valor,
                            sizeof(valor));
    }
  }
  const std::pair<const char*, DWORD> partes[] = {
      {"fundo", DWMWA_CAPTION_COLOR}, {"texto", DWMWA_TEXT_COLOR}};
  for (const auto& [nome, atributo] : partes) {
    const auto achado = cores.find(EncodableValue(nome));
    LONG rgb = 0;
    if (achado == cores.end() || !LerInteiro(achado->second, &rgb)) continue;
    const COLORREF cor = Cor(rgb);
    DwmSetWindowAttribute(janela_, atributo, &cor, sizeof(cor));
  }
}

EncodableValue Janela::Posicao() const {
  WINDOWPLACEMENT lugar = {};
  lugar.length = sizeof(lugar);
  if (!GetWindowPlacement(janela_, &lugar)) return EncodableValue();
  const bool maximizada =
      lugar.showCmd == SW_SHOWMAXIMIZED ||
      (lugar.showCmd == SW_SHOWMINIMIZED &&
       (lugar.flags & WPF_RESTORETOMAXIMIZED) != 0);
  const RECT& r = lugar.rcNormalPosition;
  return EncodableValue(EncodableList{
      EncodableValue(static_cast<int32_t>(r.left)),
      EncodableValue(static_cast<int32_t>(r.top)),
      EncodableValue(static_cast<int32_t>(r.right)),
      EncodableValue(static_cast<int32_t>(r.bottom)),
      EncodableValue(maximizada ? 1 : 0),
  });
}

bool Janela::Posicionar(const EncodableList& lugar) {
  LONG n[5] = {};
  if (lugar.size() != 5) return false;
  for (size_t i = 0; i < 5; i++) {
    if (!LerInteiro(lugar[i], &n[i])) return false;
  }
  // a barra de titulo precisa estar em alguma tela: o monitor de antes pode nao estar mais ligado
  RECT barra = {n[0], n[1], n[2], n[1] + 32};
  if (n[2] <= n[0] || n[3] <= n[1] ||
      MonitorFromRect(&barra, MONITOR_DEFAULTTONULL) == nullptr) {
    return false;
  }
  WINDOWPLACEMENT novo = {};
  novo.length = sizeof(novo);
  if (!GetWindowPlacement(janela_, &novo)) return false;
  const int como = n[4] != 0 ? SW_SHOWMAXIMIZED : SW_SHOWNORMAL;
  novo.rcNormalPosition = {n[0], n[1], n[2], n[3]};
  // ainda escondida, quem a mostra e' o primeiro quadro
  novo.showCmd = IsWindowVisible(janela_) ? como : SW_HIDE;
  if (!SetWindowPlacement(janela_, &novo)) return false;
  // indo para uma tela de outra escala, a primeira ida refaz o tamanho pela escala (WM_DPICHANGED), e o guardado ja' e' o de
  // la': a segunda, com a janela na tela certa, poe o tamanho exato
  if (!SetWindowPlacement(janela_, &novo)) return false;
  como_mostrar_ = como;
  return true;
}
