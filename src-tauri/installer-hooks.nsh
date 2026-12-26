; Avant chaque installation, retire les moteurs de la version précédente :
; leurs fichiers changent de nom ou de place d'une version à l'autre.
!macro NSIS_HOOK_PREINSTALL
  RMDir /r "$INSTDIR\engines"
!macroend
