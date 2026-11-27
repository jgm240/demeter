class UpdaterError(Exception):
    """An expected failure with a message that is safe and useful to show the user."""


class ApiError(UpdaterError):
    def __init__(self, message, status=None):
        UpdaterError.__init__(self, message)
        self.status = status


class AuthError(ApiError):
    pass
